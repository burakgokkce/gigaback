//! Deleting, with every rule re-checked right before the delete.

use crate::rules;
use crate::scan::{Item, Kind, is_real_dir};
use std::fs;
use std::path::Path;

/// Removes one item. Projects: the whole folder. Global caches: their contents.
pub fn remove(item: &Item, home: &Path) -> Result<(), String> {
    let p = &item.path;
    if !is_real_dir(p) {
        return Err("no longer a folder (or is a link)".into());
    }
    match item.kind {
        Kind::Project => {
            let parent = p.parent().ok_or("no parent")?;
            let name = p.file_name().ok_or("no name")?.to_string_lossy();
            if rules::project_rule(&name, parent).is_none() {
                return Err("marker file is gone; skipped".into());
            }
            fs::remove_dir_all(p).map_err(|e| e.to_string())
        }
        Kind::Global => {
            if !rules::global_caches(home).iter().any(|c| &c.path == p) {
                return Err("not a known cache path; skipped".into());
            }
            let mut first_err = None;
            for e in fs::read_dir(p).map_err(|e| e.to_string())?.flatten() {
                let ep = e.path();
                let r = match e.file_type() {
                    Ok(t) if t.is_dir() => fs::remove_dir_all(&ep),
                    _ => fs::remove_file(&ep),
                };
                if let Err(err) = r {
                    first_err.get_or_insert(format!("{}: {err}", ep.display()));
                }
            }
            first_err.map_or(Ok(()), Err)
        }
    }
}
