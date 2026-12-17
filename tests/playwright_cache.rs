use std::{fs, process::Command};

#[test]
fn scan_finds_playwright_browsers() {
    let home = tempfile::tempdir().unwrap();
    let base = if cfg!(target_os = "macos") {
        home.path().join("Library/Caches")
    } else if cfg!(windows) {
        home.path().join("AppData/Local")
    } else {
        home.path().join(".cache")
    };
    let browsers = base.join("ms-playwright");
    fs::create_dir_all(&browsers).unwrap();
    fs::write(browsers.join("fixture"), b"browser").unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_gigaback"))
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("LOCALAPPDATA", &base)
        .env_remove("XDG_CACHE_HOME")
        .args(["scan", "--only", "playwright", "--min-mb", "0", "--json"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let items = report["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["path"], serde_json::json!(browsers));
    assert_eq!(items[0]["kind"], "global");
    assert!(
        items[0]["label"]
            .as_str()
            .unwrap()
            .contains("npx playwright install")
    );
}
