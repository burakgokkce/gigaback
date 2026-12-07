//! gigaback: get your gigabytes back from dev tool leftovers.

mod clean;
mod rules;
mod scan;

use clap::{Args, Parser, Subcommand, ValueEnum};
use scan::{Item, Kind, Options};
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "gigaback", version, about = "Get your gigabytes back: find and safely clean dev build folders and tool caches.")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[command(flatten)]
    f: Filters,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show what can be freed (default; deletes nothing)
    Scan {
        #[command(flatten)]
        f: Filters,
    },
    /// Delete what the scan finds, after asking
    Clean {
        #[command(flatten)]
        f: Filters,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// List every rule gigaback knows
    Rules,
}

#[derive(Args, Clone, Default)]
struct Filters {
    /// Folders to search for projects (default: your home folder)
    paths: Vec<PathBuf>,
    /// Only projects untouched for at least this many days
    #[arg(long, value_name = "DAYS", default_value_t = 0)]
    older_than: u64,
    /// Hide items smaller than this many megabytes
    #[arg(long, value_name = "MB", default_value_t = 1)]
    min_mb: u64,
    /// Only these rule ids (comma separated, see `gigaback rules`)
    #[arg(long, value_delimiter = ',')]
    only: Vec<String>,
    /// Skip global tool caches (Xcode, npm, Gradle, Homebrew…)
    #[arg(long)]
    no_global: bool,
    /// Skip project folders (node_modules, target, Pods…)
    #[arg(long)]
    no_projects: bool,
    /// Machine-readable output
    #[arg(long)]
    json: bool,
    #[arg(long, value_enum)]
    lang: Option<Lang>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Lang {
    En,
    Tr,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(home) = home() else {
        eprintln!("error: cannot find your home folder");
        return ExitCode::from(2);
    };
    match cli.cmd {
        Some(Cmd::Rules) => {
            for r in rules::PROJECT_RULES {
                println!("{:<16} {:<14} next to {}", r.id, r.dir, r.markers.join(" | "));
            }
            for c in rules::global_caches(&home) {
                println!("{:<16} {}", c.id, c.path.display());
            }
            ExitCode::SUCCESS
        }
        Some(Cmd::Clean { f, yes }) => run(f, home, Some(yes)),
        Some(Cmd::Scan { f }) => run(f, home, None),
        None => run(cli.f, home, None),
    }
}

fn run(f: Filters, home: PathBuf, clean: Option<bool>) -> ExitCode {
    let tr = f.lang.map(|l| matches!(l, Lang::Tr)).unwrap_or_else(|| {
        std::env::var("LANG").map(|l| l.to_lowercase().starts_with("tr")).unwrap_or(false)
    });
    let t = |en: &'static str, trs: &'static str| if tr { trs } else { en };
    let opts = Options {
        roots: if f.paths.is_empty() { vec![home.clone()] } else { f.paths.clone() },
        home: home.clone(),
        projects: !f.no_projects,
        globals: !f.no_global,
        older_than_days: f.older_than,
        min_bytes: f.min_mb * 1_000_000,
        only: f.only.clone(),
    };
    if !f.json {
        eprintln!("{}", t("Scanning…", "Taranıyor…"));
    }
    let items = scan::find(&opts);
    let total: u64 = items.iter().map(|i| i.bytes).sum();

    if f.json && clean.is_none() {
        println!("{}", serde_json::json!({ "total_bytes": total, "items": items }));
        return ExitCode::SUCCESS;
    }
    if !f.json {
        print_report(&items, total, &home, tr);
    }
    let Some(yes) = clean else {
        if !items.is_empty() {
            println!("\n{}", t("Nothing was deleted. Run `gigaback clean` to free this space.", "Hiçbir şey silinmedi. Bu alanı boşaltmak için `gigaback clean` çalıştır."));
        }
        return ExitCode::SUCCESS;
    };
    if items.is_empty() {
        return ExitCode::SUCCESS;
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            eprintln!("{}", t("Not a terminal: add --yes to delete.", "Terminal değil: silmek için --yes ekle."));
            return ExitCode::from(2);
        }
        print!("\n{} {} ({})? [y/N] ", t("Delete", "Silinsin mi:"), items.len(), human(total));
        let _ = std::io::stdout().flush();
        let mut l = String::new();
        let _ = std::io::stdin().lock().read_line(&mut l);
        if !matches!(l.trim().to_lowercase().as_str(), "y" | "yes" | "e" | "evet") {
            println!("{}", t("Cancelled.", "İptal edildi."));
            return ExitCode::SUCCESS;
        }
    }
    let (mut freed, mut failed) = (0u64, Vec::new());
    for i in &items {
        match clean::remove(i, &home) {
            Ok(()) => freed += i.bytes,
            Err(e) => failed.push((i.path.display().to_string(), e)),
        }
    }
    if f.json {
        println!("{}", serde_json::json!({ "freed_bytes": freed, "failed": failed }));
    } else {
        println!("\n✓ {} {}", human(freed), t("freed.", "boşaltıldı."));
        for (p, e) in &failed {
            println!("  ! {p}: {e}");
        }
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn print_report(items: &[Item], total: u64, home: &std::path::Path, tr: bool) {
    let t = |en: &'static str, trs: &'static str| if tr { trs } else { en };
    if items.is_empty() {
        println!("{}", t("Nothing to clean. 🎉", "Temizlenecek bir şey yok. 🎉"));
        return;
    }
    let short = |p: &std::path::Path| match p.strip_prefix(home) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    };
    for (kind, title) in [(Kind::Global, t("Tool caches", "Araç önbellekleri")), (Kind::Project, t("Project folders", "Proje klasörleri"))] {
        let group: Vec<&Item> = items.iter().filter(|i| i.kind == kind).collect();
        if group.is_empty() {
            continue;
        }
        let sum: u64 = group.iter().map(|i| i.bytes).sum();
        println!("\n{title}  ({})", human(sum));
        for i in group.iter().take(if kind == Kind::Project { 25 } else { usize::MAX }) {
            let idle = i.idle_days.filter(|d| *d > 0).map(|d| format!("  {d}{}", t("d idle", "g dokunulmadı"))).unwrap_or_default();
            println!("  {:>9}  {:<26} {}{idle}", human(i.bytes), i.label, short(&i.path));
        }
        if kind == Kind::Project && group.len() > 25 {
            println!("  … {} {}", group.len() - 25, t("more", "tane daha"));
        }
    }
    println!("\n{} {}", t("Total reclaimable:", "Boşaltılabilir toplam:"), human(total));
}

fn human(b: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1000.0 && u < units.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 { format!("{b} B") } else { format!("{v:.1} {}", units[u]) }
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn opts(root: &std::path::Path, home: &std::path::Path) -> Options {
        Options { roots: vec![root.into()], home: home.into(), projects: true, globals: true, older_than_days: 0, min_bytes: 0, only: vec![] }
    }

    fn put(p: &std::path::Path, bytes: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![7u8; bytes]).unwrap();
    }

    #[test]
    fn finds_only_folders_with_markers() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(&r.join("web/package.json"), 10);
        put(&r.join("web/node_modules/a/index.js"), 5000);
        put(&r.join("notes/node_modules/x.txt"), 5000); // no package.json
        put(&r.join("photos/build/x.jpg"), 5000); // random build folder
        put(&r.join("app/build.gradle"), 10);
        put(&r.join("app/build/out.apk"), 5000);
        put(&r.join("rs/Cargo.toml"), 10);
        put(&r.join("rs/target/debug/bin"), 5000);
        let items = scan::find(&opts(r, r));
        let mut got: Vec<String> = items.iter().map(|i| i.path.strip_prefix(r).unwrap().display().to_string()).collect();
        got.sort();
        assert_eq!(got, ["app/build", "rs/target", "web/node_modules"]);
        assert!(items.iter().all(|i| i.bytes >= 5000));
    }

    #[test]
    fn cmake_builds_need_both_markers_at_scan_and_cleanup() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let project = root.join("native");
        let debug = project.join("cmake-build-debug");
        let release = project.join("cmake-build-release");
        let cache = debug.join("CMakeCache.txt");
        put(&project.join("CMakeLists.txt"), 10);
        put(&cache, 100);
        put(&debug.join("output"), 100);
        put(&release.join("CMakeCache.txt"), 100);
        put(&project.join("cmake-build-notes/keep.txt"), 100);
        put(&project.join("cmake-build-/CMakeCache.txt"), 100);
        put(&root.join("other/cmake-build-debug/CMakeCache.txt"), 100);
        #[cfg(unix)]
        {
            let link = project.join("cmake-build-linked");
            fs::create_dir(&link).unwrap();
            std::os::unix::fs::symlink(&cache, link.join("CMakeCache.txt")).unwrap();
            put(&link.join("keep.txt"), 100);
        }

        let items = scan::find(&opts(root, root));
        let mut paths: Vec<_> = items.iter().map(|item| item.path.clone()).collect();
        paths.sort();
        assert_eq!(paths, [debug.clone(), release]);
        assert!(items.iter().all(|item| item.rule == "cmake-build"));

        let debug_item = items.iter().find(|item| item.path == debug).unwrap();
        fs::remove_file(cache).unwrap();
        assert!(clean::remove(debug_item, root).is_err());
        assert!(debug.join("output").is_file());
    }

    #[test]
    fn does_not_descend_into_matches_or_follow_symlinks() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(&r.join("web/package.json"), 10);
        put(&r.join("web/node_modules/pkg/package.json"), 10);
        put(&r.join("web/node_modules/pkg/node_modules/x.js"), 10);
        #[cfg(unix)]
        {
            put(&r.join("outside/package.json"), 10);
            put(&r.join("outside/node_modules/x.js"), 10);
            std::os::unix::fs::symlink(r.join("outside"), r.join("web/link")).unwrap();
        }
        let items = scan::find(&opts(&r.join("web"), r));
        assert_eq!(items.len(), 1);
        assert!(items[0].path.ends_with("web/node_modules"));
    }

    #[test]
    fn clean_removes_project_folder_but_keeps_project() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(&r.join("web/package.json"), 10);
        put(&r.join("web/src/app.js"), 10);
        put(&r.join("web/node_modules/a.js"), 10);
        let items = scan::find(&opts(r, r));
        clean::remove(&items[0], r).unwrap();
        assert!(!r.join("web/node_modules").exists());
        assert!(r.join("web/src/app.js").exists() && r.join("web/package.json").exists());
    }

    #[test]
    fn clean_refuses_when_marker_disappeared() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(&r.join("web/package.json"), 10);
        put(&r.join("web/node_modules/a.js"), 10);
        let items = scan::find(&opts(r, r));
        fs::remove_file(r.join("web/package.json")).unwrap();
        assert!(clean::remove(&items[0], r).is_err());
        assert!(r.join("web/node_modules/a.js").exists());
    }

    #[test]
    fn global_cache_contents_go_folder_stays() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        put(&home.join(".npm/_cacache/content/blob"), 4000);
        let items = scan::find(&Options { projects: false, ..opts(home, home) });
        let npm = items.iter().find(|i| i.rule == "npm").expect("npm cache found");
        clean::remove(npm, home).unwrap();
        assert!(home.join(".npm/_cacache").is_dir());
        assert_eq!(fs::read_dir(home.join(".npm/_cacache")).unwrap().count(), 0);
    }

    #[test]
    fn older_than_filters_fresh_projects() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(&r.join("web/package.json"), 10);
        put(&r.join("web/node_modules/a.js"), 10);
        let items = scan::find(&Options { older_than_days: 30, ..opts(r, r) });
        assert!(items.iter().all(|i| i.kind != Kind::Project));
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human(999), "999 B");
        assert_eq!(human(1_500_000), "1.5 MB");
        assert_eq!(human(12_300_000_000), "12.3 GB");
    }
}

#[cfg(test)]
mod hidden_tests {
    use super::*;
    #[test]
    fn skips_hidden_tool_folders() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join(".claude/plugins/x/node_modules")).unwrap();
        std::fs::write(r.join(".claude/plugins/x/package.json"), "{}").unwrap();
        std::fs::write(r.join(".claude/plugins/x/node_modules/a.js"), "x").unwrap();
        let o = Options { roots: vec![r.into()], home: r.into(), projects: true, globals: false, older_than_days: 0, min_bytes: 0, only: vec![] };
        assert!(scan::find(&o).is_empty());
    }
}
