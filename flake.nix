{
  description = "driftcheck — declarative dotfile and dev-environment drift checker";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt-tree);

      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          driftcheck = pkgs.callPackage ./nix/package.nix { src = self; };
          default = self.packages.${system}.driftcheck;
        }
      );

      apps = forAllSystems (system: {
        driftcheck = {
          type = "app";
          program = "${self.packages.${system}.driftcheck}/bin/driftcheck";
        };
        default = self.apps.${system}.driftcheck;
      });

      checks = forAllSystems (system: {
        # Building the package runs the test suite (`cargo test --locked`)
        # in the check phase, so this also verifies the tests pass.
        driftcheck = self.packages.${system}.driftcheck;
        default = self.checks.${system}.driftcheck;
      });

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            # Toolchain for the validation commands in AGENTS.md:
            # `cargo fmt --all -- --check`, `cargo test`,
            # and `cargo clippy --all-targets -- -D warnings`.
            # No system libraries are needed to build driftcheck itself
            # (pure-Rust dependencies), and the tools driftcheck *checks*
            # (pip, npm, docker, …) deliberately come from the host PATH.
            packages = with pkgs; [
              cargo
              rustc
              clippy
              rustfmt
              rust-analyzer
              nixfmt
            ];
          };
        }
      );
    };
}
