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

      # Add driftcheck to an existing nixpkgs instance:
      #
      #   nixpkgs.overlays = [ inputs.driftcheck.overlays.default ];
      #   environment.systemPackages = [ pkgs.driftcheck ];
      overlays.default = final: _prev: {
        driftcheck = final.callPackage ./nix/package.nix { src = self; };
      };
      overlays.driftcheck = self.overlays.default;

      # Install driftcheck system-wide on NixOS:
      #
      #   imports = [ inputs.driftcheck.nixosModules.default ];
      #   programs.driftcheck.enable = true;
      #
      # The package defaults to this flake's source built with the importing
      # system's nixpkgs, so the overlay is not required and driftcheck's
      # dependencies match the rest of the system. Without the module, the
      # overlay above does the same through `environment.systemPackages`.
      nixosModules.default =
        {
          config,
          lib,
          pkgs,
          ...
        }:
        import ./nix/nixos-module.nix {
          inherit config lib;
          defaultPackage = pkgs.callPackage ./nix/package.nix { src = self; };
        };
      nixosModules.driftcheck = self.nixosModules.default;

      apps = forAllSystems (system: {
        driftcheck = {
          type = "app";
          program = "${self.packages.${system}.driftcheck}/bin/driftcheck";
        };
        default = self.apps.${system}.driftcheck;
      });

      checks = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          nixos = nixpkgs.lib.nixosSystem {
            inherit system;
            modules = [
              self.nixosModules.default
              { programs.driftcheck.enable = true; }
            ];
          };
        in
        {
          # Building the package runs the test suite (`cargo test --locked`)
          # in the check phase, so this also verifies the tests pass.
          driftcheck = self.packages.${system}.driftcheck;

          # Evaluate the NixOS module and confirm it installs the package.
          nixos-module =
            assert nixpkgs.lib.elem nixos.config.programs.driftcheck.package
              nixos.config.environment.systemPackages;
            pkgs.runCommand "driftcheck-nixos-module-check" { } ''
              test -x ${nixos.config.programs.driftcheck.package}/bin/driftcheck
              mkdir -p $out
            '';

          overlay = (pkgs.extend self.overlays.default).driftcheck;

          default = self.checks.${system}.driftcheck;
        }
      );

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
