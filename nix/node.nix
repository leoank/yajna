# The yajna node as a user service (ADR-0049): a home-manager module, a launchd agent on
# macOS and a systemd user unit on Linux, running `yajna node run`. Imported by a home
# configuration (neusis) from this flake's `homeManagerModules.node`.
self:
{ config, lib, pkgs, ... }:
let
  cfg = config.services.yajna-node;
  args = [ "node" "run" ]
    ++ lib.optionals (cfg.socket != null) [ "--socket" cfg.socket ]
    ++ (if cfg.port == null then [ "--no-port" ] else [ "--port" (toString cfg.port) ]);
  command = [ (lib.getExe cfg.package) ] ++ args;
  path = lib.makeBinPath cfg.path;
in
{
  options.services.yajna-node = {
    enable = lib.mkEnableOption "the yajna node: every notebook registered on this machine, always on, with a home page across them";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.yajna;
      defaultText = lib.literalExpression "yajna.packages.\${system}.yajna";
      description = "The yajna to run.";
    };
    port = lib.mkOption {
      type = lib.types.nullOr lib.types.port;
      default = 7464;
      description = "The loopback port; every request needs the token `yajna node url` prints. null for the socket only.";
    };
    socket = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "The unix socket; null for serve.sock in yajna's state directory.";
    };
    path = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ pkgs.git ];
      defaultText = lib.literalExpression "[ pkgs.git ]";
      description = "Programs the node runs: git for reviews, changes and worktrees.";
    };
  };

  config = lib.mkIf cfg.enable (lib.mkMerge [
    (lib.mkIf pkgs.stdenv.hostPlatform.isDarwin {
      launchd.agents.yajna-node = {
        enable = true;
        config = {
          ProgramArguments = command;
          RunAtLoad = true;
          KeepAlive = true;
          EnvironmentVariables.PATH = "${path}:/usr/bin:/bin";
          StandardOutPath = "${config.home.homeDirectory}/Library/Logs/yajna-node.log";
          StandardErrorPath = "${config.home.homeDirectory}/Library/Logs/yajna-node.log";
        };
      };
    })
    (lib.mkIf pkgs.stdenv.hostPlatform.isLinux {
      systemd.user.services.yajna-node = {
        Unit.Description = "yajna node: every registered notebook, always on";
        Service = {
          ExecStart = lib.escapeShellArgs command;
          Environment = [ "PATH=${path}" ];
          Restart = "on-failure";
          RestartSec = 5;
        };
        Install.WantedBy = [ "default.target" ];
      };
    })
  ]);
}
