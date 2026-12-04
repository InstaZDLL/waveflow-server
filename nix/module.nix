# services.waveflow-server: the server as a systemd service on NixOS.
#
# Every setting of the server is an environment variable (src/config/), so the
# module names three of them as options and passes the rest through
# `settings`, and secrets through `environmentFile`, which stays out of the
# world-readable store. docs/guides/nix.md shows it in use.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.waveflow-server;
  inherit (lib) mkOption types;

  toEnv = value: if lib.isBool value then lib.boolToString value else toString value;
in
{
  options.services.waveflow-server = {
    enable = lib.mkEnableOption "WaveFlow Server, a self-hosted music server";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.waveflow-server;
      defaultText = lib.literalExpression "waveflow-server.packages.\${system}.waveflow-server";
      description = "The server to run.";
    };

    dataDir = mkOption {
      type = types.path;
      default = "/var/lib/waveflow-server";
      description = ''
        `WAVEFLOW_DATA_DIR`: the database, the instance key, the caches and the
        setup token of the first start. Back up `waveflow.db` and
        `instance.key` together.
      '';
    };

    bind = mkOption {
      type = types.str;
      default = "127.0.0.1:4533";
      example = "0.0.0.0:4533";
      description = "`WAVEFLOW_BIND`: the address and port the server listens on.";
    };

    settings = mkOption {
      type = types.attrsOf (
        types.oneOf [
          types.str
          types.int
          types.bool
        ]
      );
      default = { };
      example = {
        WAVEFLOW_PUBLIC_URL = "https://music.example.org";
        WAVEFLOW_MUSIC_DIR = "/srv/music";
        WAVEFLOW_LOG_FORMAT = "json";
      };
      description = ''
        Any other environment variable the server reads, by its name. The
        operations guide (docs/guides/operations.md) describes them. A boolean
        is written `true` or `false`.
      '';
    };

    environmentFile = mkOption {
      type = types.nullOr types.path;
      default = null;
      example = "/run/secrets/waveflow-server.env";
      description = ''
        A file of `NAME=value` lines read when the service starts, for the
        settings that are secrets (`WAVEFLOW_SETUP_TOKEN`, an OIDC client
        secret, scrobbler keys): what `settings` holds lands in the Nix store,
        readable by every user of the machine.
      '';
    };

    user = mkOption {
      type = types.str;
      default = "waveflow";
      description = ''
        The account the server runs as. It must be able to read the music
        folders, and to write into those that receive uploads.
      '';
    };

    group = mkOption {
      type = types.str;
      default = "waveflow";
      description = "The group the server runs as.";
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.waveflow-server = {
      description = "WaveFlow Server";
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      environment = lib.mapAttrs (_: toEnv) cfg.settings // {
        WAVEFLOW_DATA_DIR = toString cfg.dataDir;
        WAVEFLOW_BIND = cfg.bind;
      };
      serviceConfig = {
        ExecStart = "${lib.getExe cfg.package} serve";
        User = cfg.user;
        Group = cfg.group;
        EnvironmentFile = lib.optional (cfg.environmentFile != null) cfg.environmentFile;
        Restart = "on-failure";
        UMask = "0027";
        NoNewPrivileges = true;
        PrivateTmp = true;
        PrivateDevices = true;
        ProtectSystem = "full";
        ProtectKernelTunables = true;
        ProtectKernelModules = true;
        ProtectControlGroups = true;
        RestrictSUIDSGID = true;
        LockPersonality = true;
      };
    };

    systemd.tmpfiles.settings.waveflow-server.${toString cfg.dataDir}.d = {
      inherit (cfg) user group;
      mode = "0700";
    };

    users.users = lib.mkIf (cfg.user == "waveflow") {
      waveflow = {
        isSystemUser = true;
        inherit (cfg) group;
        home = cfg.dataDir;
      };
    };

    users.groups = lib.mkIf (cfg.group == "waveflow") { waveflow = { }; };
  };
}
