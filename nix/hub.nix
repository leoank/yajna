# The yajna hub as a user service (ADR-0050): a home-manager module, a systemd user unit on
# Linux (its user lingering) and a launchd agent on macOS, running `yajna hub run`. Its
# tokens live in its state directory; issue them with `yajna hub token new` there.
self:
{ config, lib, pkgs, ... }:
let
  cfg = config.services.yajna-hub;
  command = [ (lib.getExe cfg.package) "hub" "run" "--listen" cfg.listen ]
    ++ lib.optionals (cfg.state != null) [ "--state" cfg.state ];
in
{
  options.services.yajna-hub = {
    enable = lib.mkEnableOption "the yajna hub: every machine's notebooks, through the link each node holds to it";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.yajna;
      defaultText = lib.literalExpression "yajna.packages.\${system}.yajna";
      description = "The yajna to run.";
    };
    listen = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:7465";
      description = "Where to listen: loopback, for a VPN, a tunnel or a reverse proxy to bring requests to.";
    };
    state = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "The hub's state directory, with tokens.json; null for hub/ in yajna's state directory.";
    };
  };

  config = lib.mkIf cfg.enable (lib.mkMerge [
    (lib.mkIf pkgs.stdenv.hostPlatform.isLinux {
      systemd.user.services.yajna-hub = {
        Unit.Description = "yajna hub: every machine's notebooks";
        Service = {
          ExecStart = lib.escapeShellArgs command;
          Restart = "on-failure";
          RestartSec = 5;
        };
        Install.WantedBy = [ "default.target" ];
      };
    })
    (lib.mkIf pkgs.stdenv.hostPlatform.isDarwin {
      launchd.agents.yajna-hub = {
        enable = true;
        config = {
          ProgramArguments = command;
          RunAtLoad = true;
          KeepAlive = true;
          StandardOutPath = "${config.home.homeDirectory}/Library/Logs/yajna-hub.log";
          StandardErrorPath = "${config.home.homeDirectory}/Library/Logs/yajna-hub.log";
        };
      };
    })
  ]);
}
