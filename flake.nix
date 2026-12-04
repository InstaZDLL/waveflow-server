{
  description = "WaveFlow Server: a self-hosted music server with an OpenSubsonic façade";

  # `nix build` builds the server for the machine it runs on, web client
  # included, under the sandbox; `nix flake check` builds it again with the
  # checks below. docs/guides/nix.md is the guide, and the hashes a dependency
  # change asks for are listed there and at the top of nix/package.nix.
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # The compiler is rust-toolchain.toml's, an exact version, which nixpkgs
    # may not carry yet: rust-overlay reads that file, so the flake never names
    # a version of its own for check-toolchain-pin.sh to chase.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      pkgsFor =
        system:
        import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
      forAllSystems = f: lib.genAttrs systems (system: f (pkgsFor system));
    in
    {
      packages = forAllSystems (pkgs: rec {
        waveflow-server = pkgs.callPackage ./nix/package.nix { };
        default = waveflow-server;
      });

      overlays.default = final: _prev: {
        waveflow-server = self.packages.${final.stdenv.hostPlatform.system}.waveflow-server;
      };

      nixosModules.default = import ./nix/module.nix self;

      checks = forAllSystems (
        pkgs:
        let
          package = self.packages.${pkgs.stdenv.hostPlatform.system}.waveflow-server;
          # The module evaluated in a minimal system, down to its unit file:
          # an option that does not type-check fails here, without booting a
          # machine.
          nixos = lib.nixosSystem {
            inherit (pkgs.stdenv.hostPlatform) system;
            modules = [
              self.nixosModules.default
              {
                services.waveflow-server = {
                  enable = true;
                  environmentFile = "/run/secrets/waveflow-server.env";
                  settings.WAVEFLOW_PUBLIC_URL = "https://music.example.org";
                };
                boot.isContainer = true;
                system.stateVersion = "25.11";
              }
            ];
          };
        in
        {
          inherit package;
          # The wrapper hands over the FFmpeg of the closure, and the binary
          # answers the version Cargo.toml names.
          runs = pkgs.runCommand "waveflow-server-runs" { } ''
            version="$(${lib.getExe package} --version)"
            echo "$version"
            [ "$version" = "waveflow-server ${package.version}" ]
            grep -q 'WAVEFLOW_FFMPEG_PATH' ${lib.getExe package}
            touch "$out"
          '';
          module = nixos.config.systemd.units."waveflow-server.service".unit;
        }
      );
    };
}
