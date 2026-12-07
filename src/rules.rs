//! What gigaback knows how to clean. Everything here is regenerable:
//! a reinstall, rebuild or re-download brings it back.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// A build or dependency folder inside a project, recognised by its name
/// and a marker file next to it (so a random `build/` folder is never touched).
pub struct ProjectRule {
    pub id: &'static str,
    pub dir: &'static str,
    pub markers: &'static [&'static str],
    pub label: &'static str,
}

const CMAKE_BUILD_PATTERN: &str = "cmake-build-*";

pub const PROJECT_RULES: &[ProjectRule] = &[
    ProjectRule { id: "node_modules", dir: "node_modules", markers: &["package.json"], label: "Node dependencies" },
    ProjectRule { id: "next", dir: ".next", markers: &["package.json"], label: "Next.js build" },
    ProjectRule { id: "nuxt", dir: ".nuxt", markers: &["package.json"], label: "Nuxt build" },
    ProjectRule { id: "svelte-kit", dir: ".svelte-kit", markers: &["package.json"], label: "SvelteKit build" },
    ProjectRule { id: "turbo", dir: ".turbo", markers: &["package.json"], label: "Turborepo cache" },
    ProjectRule { id: "parcel-cache", dir: ".parcel-cache", markers: &["package.json"], label: "Parcel cache" },
    ProjectRule { id: "angular-cache", dir: ".angular", markers: &["angular.json"], label: "Angular cache" },
    ProjectRule { id: "rust-target", dir: "target", markers: &["Cargo.toml"], label: "Rust build" },
    ProjectRule { id: "pods", dir: "Pods", markers: &["Podfile"], label: "CocoaPods" },
    ProjectRule { id: "swiftpm-build", dir: ".build", markers: &["Package.swift"], label: "SwiftPM build" },
    ProjectRule { id: "gradle-build", dir: "build", markers: &["build.gradle", "build.gradle.kts"], label: "Gradle build" },
    ProjectRule { id: "gradle-cache", dir: ".gradle", markers: &["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"], label: "Gradle project cache" },
    ProjectRule { id: "flutter-build", dir: "build", markers: &["pubspec.yaml"], label: "Flutter build" },
    ProjectRule { id: "dart-tool", dir: ".dart_tool", markers: &["pubspec.yaml"], label: "Dart tool cache" },
    ProjectRule { id: "venv", dir: ".venv", markers: &["pyproject.toml", "requirements.txt", "setup.py", "Pipfile"], label: "Python virtualenv" },
    ProjectRule { id: "venv", dir: "venv", markers: &["pyproject.toml", "requirements.txt", "setup.py", "Pipfile"], label: "Python virtualenv" },
    ProjectRule { id: "pytest-cache", dir: ".pytest_cache", markers: &["pyproject.toml", "requirements.txt", "setup.py", "pytest.ini", "tox.ini"], label: "pytest cache" },
    ProjectRule { id: "mypy-cache", dir: ".mypy_cache", markers: &["pyproject.toml", "requirements.txt", "setup.py", "mypy.ini"], label: "mypy cache" },
    ProjectRule { id: "zig-cache", dir: ".zig-cache", markers: &["build.zig"], label: "Zig cache" },
    ProjectRule { id: "zig-cache", dir: "zig-cache", markers: &["build.zig"], label: "Zig cache" },
    ProjectRule {
        id: "cmake-build",
        dir: CMAKE_BUILD_PATTERN,
        markers: &["CMakeLists.txt"],
        label: "CMake / CLion build",
    },
];

/// Folders never descended into while looking for projects.
pub const SKIP_DIRS: &[&str] = &["Library", "AppData", "Applications"];

pub fn project_rule(dir_name: &OsStr, parent: &Path) -> Option<&'static ProjectRule> {
    let dir_name = dir_name.to_str()?;
    PROJECT_RULES.iter().find(|r| {
        if r.dir == CMAKE_BUILD_PATTERN {
            if !dir_name
                .strip_prefix("cmake-build-")
                .is_some_and(|suffix| !suffix.is_empty())
            {
                return false;
            }
            // A name alone is too broad; require evidence of a configured build.
            let build = parent.join(dir_name);
            fs::symlink_metadata(&build).is_ok_and(|m| m.is_dir())
                && fs::symlink_metadata(build.join("CMakeCache.txt")).is_ok_and(|m| m.is_file())
                && r.markers
                    .iter()
                    .any(|m| fs::symlink_metadata(parent.join(m)).is_ok_and(|m| m.is_file()))
        } else {
            r.dir == dir_name && r.markers.iter().any(|m| parent.join(m).is_file())
        }
    })
}

/// A tool cache in a fixed place. Its *contents* are removed; the folder stays.
pub struct GlobalCache {
    pub id: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
}

pub fn global_caches(home: &Path) -> Vec<GlobalCache> {
    let h = |p: &str| home.join(p);
    let mut v: Vec<(&'static str, &'static str, PathBuf)> = vec![
        ("npm", "npm cache", h(".npm/_cacache")),
        ("gradle", "Gradle caches", h(".gradle/caches")),
        ("gradle-wrapper", "Gradle wrapper downloads", h(".gradle/wrapper/dists")),
        ("cargo", "Cargo registry cache", h(".cargo/registry/cache")),
        ("bun", "Bun cache", h(".bun/install/cache")),
    ];
    if cfg!(target_os = "macos") {
        v.extend([
            ("xcode-derived-data", "Xcode DerivedData", h("Library/Developer/Xcode/DerivedData")),
            ("xcode-device-support", "Xcode iOS DeviceSupport", h("Library/Developer/Xcode/iOS DeviceSupport")),
            ("xcode-device-support", "Xcode watchOS DeviceSupport", h("Library/Developer/Xcode/watchOS DeviceSupport")),
            ("xcode-previews", "SwiftUI Previews", h("Library/Developer/Xcode/UserData/Previews")),
            ("simulator-caches", "Simulator caches", h("Library/Developer/CoreSimulator/Caches")),
            ("homebrew", "Homebrew cache", h("Library/Caches/Homebrew")),
            ("cocoapods", "CocoaPods cache", h("Library/Caches/CocoaPods")),
            ("yarn", "Yarn cache", h("Library/Caches/Yarn")),
            ("pip", "pip cache", h("Library/Caches/pip")),
            ("go-build", "Go build cache", h("Library/Caches/go-build")),
            ("swiftpm", "SwiftPM cache", h("Library/Caches/org.swift.swiftpm")),
            ("pnpm", "pnpm store", h("Library/pnpm/store")),
        ]);
    } else if cfg!(windows) {
        if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            v.extend([
                ("npm", "npm cache", l.join("npm-cache/_cacache")),
                ("yarn", "Yarn cache", l.join("Yarn/Cache")),
                ("pip", "pip cache", l.join("pip/Cache")),
                ("go-build", "Go build cache", l.join("go-build")),
                ("pnpm", "pnpm store", l.join("pnpm/store")),
            ]);
        }
    } else {
        let c = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| h(".cache"));
        v.extend([
            ("yarn", "Yarn cache", c.join("yarn")),
            ("pip", "pip cache", c.join("pip")),
            ("go-build", "Go build cache", c.join("go-build")),
            ("pnpm", "pnpm store", h(".local/share/pnpm/store")),
        ]);
    }
    v.into_iter().map(|(id, label, path)| GlobalCache { id, label, path }).collect()
}
