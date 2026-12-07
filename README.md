# gigaback

**Get your gigabytes back.** One command finds the build folders and tool caches your dev tools leave behind — `node_modules`, Rust `target/`, `Pods`, `.venv`, Xcode DerivedData, Gradle, npm, pip, Homebrew — and cleans them safely.

```
$ gigaback
Tool caches  (4.1 GB)
     3.3 GB  Gradle caches              ~/.gradle/caches
   528.3 MB  Bun cache                  ~/.bun/install/cache
   304.6 MB  Gradle wrapper downloads   ~/.gradle/wrapper/dists

Project folders  (5.7 GB)
     1.3 GB  Node dependencies          ~/old-app/node_modules  41d idle
   741.3 MB  Rust build                 ~/cli/target
   695.6 MB  Node dependencies          ~/shop/frontend/node_modules
   323.8 MB  Python virtualenv          ~/analysis/.venv  9d idle

Total reclaimable: 9.8 GB

Nothing was deleted. Run `gigaback clean` to free this space.
```

## Why gigaback

- **Projects *and* tool caches in one place.** Other tools do one or the other.
- **Safe by default.** Running it only shows a report. `clean` asks before deleting anything.
- **Never guesses.** A `build/` or `target/` folder is only touched when its project file (`build.gradle`, `Cargo.toml`, …) sits next to it, and that is re-checked right before deleting. Symlinks and hidden tool folders are never followed. Only things a reinstall or rebuild brings back are listed — never simulators, emulators, Xcode Archives or Docker volumes.
- **Honest numbers.** Real disk usage, hard links (pnpm) counted once.
- **Fast, single binary.** Rust, macOS / Linux / Windows. English and Turkish (`--lang tr`).

## Install

```bash
cargo install --git https://github.com/burakgokkce/gigaback
```

Or grab a binary from [Releases](https://github.com/burakgokkce/gigaback/releases).

## Usage

```bash
gigaback                          # report for your home folder (deletes nothing)
gigaback ~/code ~/work            # only search these folders for projects
gigaback --older-than 30          # only projects untouched for 30+ days
gigaback clean --older-than 30    # delete those, after asking
gigaback clean --only node_modules,rust-target
gigaback clean --no-global        # projects only, keep tool caches
gigaback --json                   # machine-readable
gigaback rules                    # everything gigaback knows
```

## What it cleans

| Project folders (next to…) | Tool caches |
|---|---|
| `node_modules`, `.next`, `.nuxt`, `.svelte-kit`, `.turbo`, `.parcel-cache` (package.json) | Xcode DerivedData, iOS/watchOS DeviceSupport, SwiftUI Previews, Simulator caches |
| `target` (Cargo.toml) | npm, Yarn, pnpm, Bun |
| `Pods` (Podfile), `.build` (Package.swift) | Gradle caches and wrapper downloads |
| `build`, `.gradle` (build.gradle) | CocoaPods, SwiftPM, Homebrew |
| `build`, `.dart_tool` (pubspec.yaml) | pip, Go build cache, Cargo registry cache |
| `.venv`, `venv`, `.pytest_cache`, `.mypy_cache` (pyproject.toml, requirements.txt…) | |
| `.angular` (angular.json), `.zig-cache` (build.zig) | |
| `cmake-build-*` (CMakeLists.txt, with CMakeCache.txt inside the build folder) | |

For tool caches, the contents are removed and the folder stays. Everything comes back with the next install or build.

## Contributing

New rules are very welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
