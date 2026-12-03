# term-workspace-hack

The workspace-hack of Tapa's own crates and the app (E24, as Dango's E194). Cargo turns on the features of a dependency that the crates of one build need, so a single-crate run such as `cargo check -p term-config` built serde and toml_edit, and every crate above them, again with features of its own. This crate depends on each such dependency with the features all members together use, and every member depends on it, so each dependency is built once per profile. It has no code. The crates Tapa takes from `../dango/crates` depend on Dango's `ide-workspace-hack` instead and are left out here (G7 in Dango's docs/phase-15.md), so their `selftest`, `testing` and `fuzzing` features never reach Tapa's release through this one.

```mermaid
flowchart LR
    deps["dependencies of all members"] -->|"cargo hakari generate"| hack[["term-workspace-hack: Cargo.toml"]]
    config[".config/hakari.toml: platforms, xtask, Splat's and Dango's crates left out"] --> hack
    hack -->|"cargo hakari manage-deps adds it"| members["every member, the app included"]
    members -->|"single-crate build"| same["the same features and builds as the whole workspace"]
    hack -.->|"stale or missing"| lint["make lint fails"]
```

How to keep it current is in [docs/development.md](../../docs/development.md#workspace-hack).
