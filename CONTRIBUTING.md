# Contributing to driftcheck

Thanks for your interest! Bug reports, fixes, and support for more tools and
dependency managers are welcome. By participating you agree to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Getting started

```sh
git clone https://github.com/pxhale/driftcheck
cd driftcheck
cargo build
cargo run -- check --config ./drift.toml --no-tui
```

CI also builds with Rust 1.88, the oldest version the locked dependencies support.

## Project layout

- `src/config.rs` – TOML configuration schema
- `src/checks/` – check implementations and statuses
- `src/runner.rs` – runs and sorts checks
- `src/main.rs`, `src/output.rs`, `src/tui.rs` – CLI, plain/JSON output, dashboard
- `src/fix.rs` – CLI fixes
- `tests/cli.rs` – end-to-end CLI tests; unit tests live next to the code

## Before opening a pull request

Run the same checks as CI:

```sh
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## Guidelines

- Keep changes focused; open an issue first for large changes.
- Add tests for new behavior. Tests that invoke tools must use temporary
  directories and isolated fixtures.
- Update the [README](README.md) for user-visible configuration or behavior
  changes.
- Keep existing configs, JSON output, exit codes, and non-interactive use
  compatible unless the change explicitly intends otherwise.
- Checks must never run configured fixes. Fixes require confirmation unless
  the user passes `--yes`.
- Dependency versions are matched exactly. Report manager failures as errors,
  not missing packages, and pass arguments to managers as lists rather than
  through shell interpolation.

## Reporting security issues

Please do not open public issues for vulnerabilities; see
[SECURITY.md](SECURITY.md).
