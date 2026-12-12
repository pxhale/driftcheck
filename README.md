# driftcheck

A declarative dotfile and dev-environment drift checker in Rust. `driftcheck`
compares the desired state of your workspace (`drift.toml`) against the actual
state of your system—reporting missing tools, outdated versions, incorrect
environment variables, and broken symlinks alongside concrete fix commands.

## Usage

```sh
# Generate a starter config from recognized tools on PATH
driftcheck init

# Open the dashboard (the default command is also `check`)
driftcheck check
driftcheck check --config ./drift.toml --json
driftcheck check --no-tui

# Run configured fixes after confirmation; --yes skips prompts
driftcheck fix
driftcheck fix --yes
```

Checks return exit code `0` when every rule passes, `1` when a check reports
drift, and `2` for CLI/configuration errors. `init` only adds recognized tools
that are currently on `PATH` and refuses to overwrite an existing file.
The repository includes a minimal `drift.toml` that checks for Cargo, so
`cargo run` works immediately. To generate a broader config without overwriting
that starter, use `driftcheck init --output my-drift.toml`.

## Dashboard

When stdin and stdout are terminals, `check` opens an interactive dashboard.
Use **↑/↓** or **j/k** to select a check, **r** to rerun checks, **f** to
review and confirm the selected fix, and **q** to quit. Long fix commands can
be scrolled in the confirmation dialog. Fix commands run with the terminal
attached so interactive package managers can prompt; press Enter afterward to
return and rerun checks.

The dashboard checks only the configured tools and rules; it does not discover
or upgrade dependencies automatically. Custom checks execute their configured
shell commands on each refresh. `--json`, `--no-tui`, or redirected input/output
use non-interactive output. The exit code reflects the final checks and any
failed fix commands.

## Configuration

All sections are optional and may be repeated:

```toml
[[tool]]
name = "cargo"
version_cmd = "cargo --version"
min_version = "1.85.0"
fix = "rustup update stable"

[[env]]
name = "EDITOR"
expected = "nvim"

[[path]]
target = "~/.config/nvim/init.lua"
must_exist = true
symlink_to = "~/dotfiles/nvim/init.lua"

[[command]]
name = "docker daemon running"
run = "docker info >/dev/null 2>&1"
fix = "sudo systemctl start docker"

[[dependency]]
manager = "pip"
name = "requests"
version = "2.32.3"
executable = "~/.venvs/my-project/bin/pip"
fix = "~/.venvs/my-project/bin/pip install requests==2.32.3"

[[dependency]]
manager = "pnpm"
name = "typescript"
path = "~/projects/my-app"
version = "5.7.3"

[[dependency]]
manager = "maven"
name = "org.slf4j:slf4j-api"
path = "~/projects/my-java-app"
version = "2.0.16"

[[dependency]]
manager = "custom"
name = "my-package"
executable = "/path/to/package-list-adapter"
args = ["list"]
version = "1.0"
```

Unknown configuration fields are rejected, including misspelled section or rule
fields. `version_cmd` is required when a tool declares `min_version`. Paths
expand `~` and environment variables. For `[[path]]`, `must_exist` defaults to
`true`; a broken symlink does not satisfy this requirement. Set it to `false`
to allow a missing path.

Custom checks and tool version commands are shell commands executed during
checks; only use trusted configurations. A nonzero custom-check exit status is
reported as drift. Fix strings are shell commands and are never run by `check`.
CLI fixes inherit the terminal or redirected standard streams, so interactive
commands can prompt and their output remains visible. Use `fix --yes` when
redirecting input intended for the fix command rather than the confirmation
prompt.

### Dependency checks

`[[dependency]]` checks a package managed by `pip`, `npm`, `pnpm`, `cargo`,
`maven`, `gradle`, or a custom adapter. The optional `version` is an **exact** resolved version,
not a minimum or version range; this avoids assuming every ecosystem uses
SemVer. Omit it to check only that the package is present. `path` sets the
working directory (relative to where driftcheck runs); `executable` overrides
the manager executable, for example to select a Python virtual environment.
Executable overrides are passed directly to the OS, not through a shell.
Use absolute executable paths for virtual environments or project wrappers.
No install or update happens unless an explicit `fix` is confirmed.

- `pip` checks packages in the environment of the selected `pip` executable.
- `npm` and `pnpm` check the current project's installed direct dependencies,
  including development and optional dependencies.
- `cargo` checks globally installed Cargo binaries (`cargo install --list`),
  not dependencies in a project's manifest.
- `maven` checks resolved project dependencies (`group:artifact`) using
  `mvn --offline dependency:list`; `gradle` checks the `runtimeClasspath`
  configuration using `gradle --offline dependencies`. The required Maven
  plugin and artifacts must already be available locally. Other Gradle
  configurations are not included. Gradle dependency constraints alone do not
  count as resolved packages; unresolvable entries report `ERROR`.
- `custom` runs the specified executable with the `args` array and expects a
  JSON array of objects containing string `name` and `version` fields, e.g.
  `[{"name":"my-package","version":"1.0"}]`. The adapter must exit nonzero
  on query failure. Names are matched exactly. This allows other managers to
  be integrated without changing driftcheck.

These manager queries can create caches or logs. Maven and Gradle may also
execute project build scripts and plugins even in offline mode; use only
trusted projects. Unresolved dependencies and manager failures report `ERROR`,
not `MISSING`. For project-specific queries, a custom `[[command]]` check
with an explicit `fix` is also available.

## Install with Nix

The repo is a Nix flake (Nix ≥ 2.28 with flakes enabled). driftcheck is a
pure-Rust binary, so the flake needs no system libraries beyond the Rust
toolchain; the tools and dependency managers it checks are always looked up
on your own `PATH` at runtime, never bundled.

### NixOS

Add this repository as a flake input and import the module:

```nix
{
  inputs.driftcheck.url = "github:pxhale/driftcheck";

  outputs =
    {
      self,
      nixpkgs,
      driftcheck,
      ...
    }:
    {
      nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
        modules = [
          driftcheck.nixosModules.default
          { programs.driftcheck.enable = true; }
        ];
      };
    };
}
```

This installs `driftcheck` into `environment.systemPackages`, so it is
available system-wide on `PATH`. The module builds the binary from this flake's
source with your own nixpkgs revision, so its dependencies match the rest of
the system; set `programs.driftcheck.package` to use a different build.

Alternatively, apply the overlay and add the package yourself:

```nix
{
  nixpkgs.overlays = [ inputs.driftcheck.overlays.default ];
  environment.systemPackages = [ pkgs.driftcheck ];
}
```

### Any Nix installation

```sh
# Run directly, without installing
nix run github:pxhale/driftcheck
nix run . -- check --config ./drift.toml --json

# Install into your user profile, or build the package
nix profile add github:pxhale/driftcheck
nix build github:pxhale/driftcheck   # binary at ./result/bin/driftcheck
```

For development this repository also provides a dev shell and formatter:

```sh
nix develop      # cargo, rustc, clippy, rustfmt
nix flake check  # builds the package (runs cargo test)
nix fmt          # format the Nix files
```

Supported systems are `x86_64-linux`, `aarch64-linux`, `x86_64-darwin`, and
`aarch64-darwin`. The package version is read from `Cargo.toml`, and its
dependencies are vendored from `Cargo.lock`, so `nix build` needs no network
access beyond fetching the pinned `nixpkgs` input and the crates in the
lockfile (cached by the Nix store afterwards).

## Contributing

Contributions and additions are welcome! Feel free to open an issue or submit a pull request with improvements, fixes, or support for more tools and dependency managers. See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md); report vulnerabilities as described in [SECURITY.md](SECURITY.md).
