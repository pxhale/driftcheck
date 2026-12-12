{
  lib,
  rustPlatform,
  # Passed in by flake.nix (`self`) so the build uses exactly the
  # git-tracked flake source tree.
  src,
}:

let
  # Derive the version from Cargo.toml so the package cannot drift
  # from the crate version checked by the release workflow.
  cargoToml = lib.importTOML ../Cargo.toml;
in
rustPlatform.buildRustPackage {
  pname = cargoToml.package.name;
  version = cargoToml.package.version;

  inherit src;

  # Vendor the exact dependencies from Cargo.lock. Pinning via the
  # lockfile avoids a cargoHash that has to be updated on every
  # Cargo.lock change.
  cargoLock.lockFile = ../Cargo.lock;

  # doCheck defaults to true: `cargo test --locked` runs in the
  # check phase. The tests only need `sh`, coreutils and the Rust
  # toolchain (all provided by the build sandbox) — the dependency
  # managers exercised by the tests are stubbed shell scripts.

  meta = {
    description = "Declarative dotfile and dev-environment drift checker in Rust";
    homepage = "https://github.com/pxhale/driftcheck";
    license = lib.licenses.mit;
    mainProgram = "driftcheck";
    platforms = lib.platforms.unix;
  };
}
