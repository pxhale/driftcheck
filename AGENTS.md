# Agent guidance

## Project

driftcheck is a Rust CLI and Ratatui dashboard for checking development
environment drift. The configuration and user-facing behavior are documented
in [README.md](README.md).

## Working in the repository

- `src/config.rs` defines the TOML schema; `src/checks/` implements checks and
  their statuses; `src/runner.rs` runs and sorts them.
- `src/main.rs`, `src/output.rs`, and `src/tui.rs` handle the CLI,
  non-interactive output, and dashboard. `src/fix.rs` handles CLI fixes.
- Keep existing configs, JSON output, exit codes, and non-interactive use
  compatible unless a change explicitly calls for otherwise.
- Checks must not run configured fixes. Fixes require confirmation unless the
  user explicitly supplies `--yes`. Remember that configured commands and
  dependency managers can execute project code or create caches.
- Dependency versions are matched exactly; report manager failures as errors,
  not missing packages. Use argument lists rather than shell interpolation for
  manager queries.
- Update the README for user-visible configuration or behavior changes, and
  add focused tests for new behavior.

## Validation

```sh
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets -- -D warnings
```

Tests live alongside implementation modules and in `tests/cli.rs`. Use
temporary directories and isolated fixtures for tests that invoke tools.
