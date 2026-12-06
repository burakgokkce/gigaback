//! Finding candidates and measuring them. Symlinks are never followed.

use crate::rules::{self, GlobalCache};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Project,
    Global,
}

#[derive(Serialize, Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub rule: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
    pub bytes: u64,
    /// Days since the project was last touched (projects only).
    pub idle_days: Option<u64>,
}

pub struct Options {
    pub roots: Vec<PathBuf>,
    pub home: PathBuf,
    pub projects: bool,
    pub globals: bool,
    pub older_than_days: u64,
    pub min_bytes: u64,
    pub only: Vec<String>,
}

pub fn find(o: &Options) -> Vec<Item> {
    let mut items = Vec::new();
    if o.projects {
        let mut found = Vec::new();
        for r in &o.roots {
            walk(r, 0, &mut found);
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.dedup_by(|a, b| a.0 == b.0);
        items.extend(found.into_par_iter().filter_map(|(path, rule)| {
            let idle = idle_days(path.parent()?);
            if idle < o.older_than_days {
                return None;
            }
            Some(Item { kind: Kind::Project, rule: rule.id, label: rule.label, bytes: size(&path), path, idle_days: Some(idle) })
        }).collect::<Vec<_>>());
    }
    if o.globals {
        let caches: Vec<GlobalCache> = rules::global_caches(&o.home);
        items.extend(caches.into_par_iter().filter(|c| is_real_dir(&c.path)).map(|c| Item {
            kind: Kind::Global, rule: c.id, label: c.label, bytes: size(&c.path), path: c.path, idle_days: None,
        }).collect::<Vec<_>>());
    }
    items.retain(|i| i.bytes >= o.min_bytes.max(1) && (o.only.is_empty() || o.only.iter().any(|x| x == i.rule)));
    items.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    items
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, &'static rules::ProjectRule)>) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if !ft.is_dir() {
            continue; // also skips symlinks
        }
        let name = e.file_name();
        let name = name.to_string_lossy();
        let path = e.path();
        if let Some(rule) = rules::project_rule(&name, dir) {
            out.push((path, rule));
            continue;
        }
        // Hidden folders hold installed tools (plugins, SDKs), not projects.
        if name.starts_with('.') || rules::SKIP_DIRS.contains(&name.as_ref()) || name == "node_modules" {
            continue;
        }
        walk(&path, depth + 1, out);
    }
}

pub fn is_real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

/// Bytes on disk, counting each hard-linked file once.
pub fn size(p: &Path) -> u64 {
    let mut seen = HashSet::new();
    size_inner(p, &mut seen)
}

fn size_inner(p: &Path, seen: &mut HashSet<(u64, u64)>) -> u64 {
    let Ok(m) = fs::symlink_metadata(p) else { return 0 };
    if m.is_symlink() {
        return 0;
    }
    if m.is_file() {
        return disk_bytes(&m, seen);
    }
    let Ok(rd) = fs::read_dir(p) else { return 0 };
    rd.flatten().map(|e| size_inner(&e.path(), seen)).sum()
}

#[cfg(unix)]
fn disk_bytes(m: &fs::Metadata, seen: &mut HashSet<(u64, u64)>) -> u64 {
    use std::os::unix::fs::MetadataExt;
    if m.nlink() > 1 && !seen.insert((m.dev(), m.ino())) {
        return 0;
    }
    m.blocks() * 512
}

#[cfg(not(unix))]
fn disk_bytes(m: &fs::Metadata, _: &mut HashSet<(u64, u64)>) -> u64 {
    m.len()
}

/// Days since anything at the top of the project (other than build folders) changed.
fn idle_days(project: &Path) -> u64 {
    let mut newest = fs::symlink_metadata(project).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    if let Ok(rd) = fs::read_dir(project) {
        for e in rd.flatten() {
            let n = e.file_name();
            if rules::project_rule(&n.to_string_lossy(), project).is_some() || n == ".git" {
                continue;
            }
            if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                newest = newest.max(t);
            }
        }
    }
    SystemTime::now().duration_since(newest).unwrap_or(Duration::ZERO).as_secs() / 86_400
}
