---
title: Rust
summary: Edition 2024, core and command line apart, few crates
load: on-demand
when: writing, changing or building Rust code
paths: "*.rs, Cargo.toml"
commands: cargo
order: 10
---
# Rust

- Edition 2024. A program is a workspace: `crates/<name>-core` holds what can be tested, `crates/<name>` the command line or
  the window.
- Usual crates: `anyhow` (every error says what was tried, on what), `clap` with `clap_complete`, `serde`, `toml`,
  `ratatui`, `gtk4`. Another one only when it saves real work.
- No `unwrap` or `expect` on what comes from outside: files, network, arguments, other programs.
- `unsafe` only at the border to C, with a line that says why it is sound.
- `cargo clippy --all-targets` before a commit. Repair a warning instead of silencing it.
- `Cargo.lock` is committed, builds use `--locked`. Release profile: `lto = "thin"`, `codegen-units = 1`, `strip = true`.
- Optional libraries that change often (codecs, graphics drivers) are opened at run time, so that an update of them does
  not keep the program from starting.
