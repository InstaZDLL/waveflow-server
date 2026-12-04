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
          overlays = [ self.overlays.default ];
        };
      forAllSystems = f: lib.genAttrs systems (system: f (pkgsFor system));
    in
    {
      packages = forAllSystems (pkgs: {
        inherit (pkgs) waveflow-server;
        default = pkgs.waveflow-server;
      });

      # The package built from the nixpkgs it is applied to, so an override
      # made there — another FFmpeg, say — reaches the server and its wrapper.
      # The compiler comes from rust-overlay's mkRustBin over that same nixpkgs,
      # which adds no `rust-bin` of its own to it.
      overlays.default = final: _prev: {
        waveflow-server = final.callPackage ./nix/package.nix {
          rust-bin = rust-overlay.lib.mkRustBin { } final;
        };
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
          # The package as an operator runs it: it answers the version
          # Cargo.toml names, boots on an empty data directory, and serves the
          # web client it was built with.
          #
          # The boot runs `ffmpeg -version` and `ffprobe -version` and refuses
          # to listen when either fails (src/media/). The sandbox's PATH holds
          # no FFmpeg, so reaching /ready means the wrapper handed over the
          # closure's two. build.rs puts a placeholder page in place of a
          # missing webapp/dist, which a build would not notice: `/` must be
          # the built client, with its hashed script, and not that page.
          runs =
            pkgs.runCommand "waveflow-server-runs"
              {
                nativeBuildInputs = [ pkgs.curl ];
              }
              ''
                server=${lib.getExe package}
                version="$("$server" --version)"
                echo "$version"
                if [ "$version" != "waveflow-server ${package.version}" ]; then
                  echo "expected waveflow-server ${package.version}" >&2
                  exit 1
                fi

                export WAVEFLOW_DATA_DIR="$TMPDIR/data"
                export WAVEFLOW_BIND=127.0.0.1:4533
                export WAVEFLOW_SETUP_TOKEN=nix-flake-check-setup-token
                "$server" serve > server.log 2>&1 &
                pid=$!

                ready=
                for _ in $(seq 1 60); do
                  if curl -fsS http://127.0.0.1:4533/ready > /dev/null 2>&1; then
                    ready=1
                    break
                  fi
                  if ! kill -0 "$pid" 2> /dev/null; then
                    break
                  fi
                  sleep 1
                done
                if [ -z "$ready" ]; then
                  echo "the server never answered /ready:" >&2
                  cat server.log >&2
                  kill "$pid" 2> /dev/null || true
                  exit 1
                fi

                curl -fsS http://127.0.0.1:4533/ > index.html
                kill "$pid"
                wait "$pid" || true
                if grep -q 'The web client is not built' index.html \
                  || ! grep -q 'assets/index-[^"]*\.js' index.html; then
                  echo "/ is not the built web client:" >&2
                  cat index.html >&2
                  exit 1
                fi
                touch "$out"
              '';
          module = nixos.config.systemd.units."waveflow-server.service".unit;
        }
      );
    };
}
