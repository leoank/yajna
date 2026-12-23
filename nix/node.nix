# The yajna node as a user service (ADR-0049): a home-manager module, a launchd agent on
# macOS and a systemd user unit on Linux, running `yajna node run`. Imported by a home
# configuration from this flake's `homeManagerModules.node`.
self:
{ config, lib, pkgs, ... }:
let
  cfg = config.services.yajna-node;
  args = [ "node" "run" ]
    ++ lib.optionals (cfg.socket != null) [ "--socket" cfg.socket ]
    ++ (if cfg.port == null then [ "--no-port" ] else [ "--port" (toString cfg.port) ])
    ++ lib.optionals (cfg.hub.url != null) [ "--hub" cfg.hub.url "--hub-token-file" cfg.hub.tokenFile ]
    ++ lib.optionals (cfg.hub.url != null && cfg.hub.proxyCommand != null) [ "--hub-proxy-command" cfg.hub.proxyCommand ];
  command = [ (lib.getExe cfg.package) ] ++ args;
  path = lib.makeBinPath cfg.path;
  # learn.toml, what starts a lesson's teacher on this machine (ADR-0063)
  learn = lib.filterAttrs (_: v: v != null) {
    teacher = "saarthi";
    inherit (cfg.learn) hub node model wait;
    token_file = cfg.learn.tokenFile;
  };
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
    hub = {
      url = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "http://hub.example.org:7465";
        description = "A hub to dial and hold a link to (ADR-0050); null for none.";
      };
      tokenFile = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        description = "The file with this node's token for the hub (`yajna hub token new node <name>` on the hub); a secret, kept out of the store.";
      };
      proxyCommand = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "ssh -W %h:%p gateway";
        description = "Reach the hub through this command's stdin and stdout, where its name does not resolve.";
      };
    };
    learn = {
      hub = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "http://hub.example:7700";
        description = "saarthi's hub, through which a lesson's teacher is started; null, and teachers are started by hand. Setting it writes ~/.config/yajna/learn.toml.";
      };
      tokenFile = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        description = "The file with yajna's client token at that hub; a secret, kept out of the store.";
      };
      node = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "bench1";
        description = "That hub's name for this machine; null for the machine's own name.";
      };
      model = lib.mkOption {
        type = lib.types.nullOr lib.types.str;
        default = null;
        example = "opus";
        description = "The model a teacher runs on; null for the node's.";
      };
      wait = lib.mkOption {
        type = lib.types.nullOr lib.types.ints.positive;
        default = null;
        description = "How long a teacher waits for an answer before its turn ends, in seconds; null for yajna's own.";
      };
    };
    path = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ pkgs.git ];
      defaultText = lib.literalExpression "[ pkgs.git ]";
      description = "Programs the node runs: git for reviews, changes and worktrees.";
    };
  };

  config = lib.mkIf cfg.enable (lib.mkMerge [
    {
      assertions = [
        {
          assertion = cfg.hub.url == null || cfg.hub.tokenFile != null;
          message = "services.yajna-node.hub.url needs services.yajna-node.hub.tokenFile";
        }
        {
          assertion = cfg.learn.hub == null || cfg.learn.tokenFile != null;
          message = "services.yajna-node.learn.hub needs services.yajna-node.learn.tokenFile";
        }
      ];
    }
    (lib.mkIf (cfg.learn.hub != null) {
      xdg.configFile."yajna/learn.toml".source = (pkgs.formats.toml { }).generate "learn.toml" learn;
    })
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
