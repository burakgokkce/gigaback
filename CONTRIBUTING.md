# Contributing

New cleanup rules are the most welcome contribution.

- **Project folder:** add a `ProjectRule` in `src/rules.rs`: the folder name and a marker file that must sit next to it (so unrelated folders with the same name are never touched).
- **Tool cache:** add it to `global_caches` for each OS where it lives. Only caches the tool re-creates on its own belong here — never user data (simulators, AVDs, Xcode Archives, Docker volumes).
- Add a test, then `cargo fmt && cargo clippy && cargo test`.
