{
  config,
  lib,
  defaultPackage,
}:

let
  cfg = config.programs.driftcheck;
in
{
  options.programs.driftcheck = {
    enable = lib.mkEnableOption "driftcheck, a declarative dotfile and dev-environment drift checker";

    package = lib.mkOption {
      type = lib.types.package;
      default = defaultPackage;
      defaultText = lib.literalMD "the `driftcheck` package provided by the flake that defines this module";
      description = ''
        The driftcheck package to install. Defaults to the package built by
        this flake; set it to override the version, for example with
        {command}`pkgs.driftcheck` when the overlay is applied.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ];
  };
}
