# Nix

The repository is a flake. It builds the server the way a release is built —
the web client first, into `webapp/dist`, then cargo, whose `build.rs` embeds
it — with the sandbox on, for `x86_64-linux` and `aarch64-linux`. The
[Nix workflow](../../.github/workflows/nix.yml) builds both on every pull
request that could break it.

The first flake was Danguilhen's, in
[#487](https://github.com/InstaZDLL/waveflow-server/pull/487).

## Building and running

The commands below need flakes, which Nix still ships as experimental: add
`experimental-features = nix-command flakes` to `nix.conf`
(`nix.settings.experimental-features` on NixOS), or pass
`--extra-experimental-features 'nix-command flakes'` to each command.

```sh
nix build github:InstaZDLL/waveflow-server
./result/bin/waveflow-server --version
```

`nix run github:InstaZDLL/waveflow-server` starts the server with the
defaults of the [operations guide](operations.md): data under `./data`,
listening on `127.0.0.1:4533`. A tag pins a release:
`github:InstaZDLL/waveflow-server/v2.5.0`.

The package's version is the one in `Cargo.toml`, read by the flake rather
than written in it, so a release commit moves both at once.

### FFmpeg comes with it

The executable is a wrapper that sets `WAVEFLOW_FFMPEG_PATH` and
`WAVEFLOW_FFPROBE_PATH` to the `ffmpeg-headless` of nixpkgs, which is part of
the package's closure. It sets them only when the environment has not: an
operator who names an FFmpeg of their own still gets that one.

## On NixOS

`nixosModules.default` adds `services.waveflow-server`:

```nix
{
  inputs.waveflow-server.url = "github:InstaZDLL/waveflow-server";

  outputs = { nixpkgs, waveflow-server, ... }: {
    nixosConfigurations.music = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        ./configuration.nix
        waveflow-server.nixosModules.default
        {
          services.waveflow-server = {
            enable = true;
            bind = "127.0.0.1:4533";
            settings = {
              WAVEFLOW_PUBLIC_URL = "https://music.example.org";
              WAVEFLOW_MUSIC_DIR = "/srv/music";
            };
            environmentFile = "/run/secrets/waveflow-server.env";
          };
        }
      ];
    };
  };
}
```

| Option | Default | What it is |
|---|---|---|
| `dataDir` | `/var/lib/waveflow-server` | `WAVEFLOW_DATA_DIR`: the database, the instance key and the caches. |
| `bind` | `127.0.0.1:4533` | `WAVEFLOW_BIND`. |
| `settings` | `{ }` | Any other variable the server reads, by name. A boolean is written `true` or `false`. |
| `environmentFile` | `null` | `NAME=value` lines read at start: the place for secrets. |
| `user`, `group` | `waveflow` | The account the service runs as, created when it is the default. |
| `package` | this flake's | The server to run. |

What `settings` holds is written into the Nix store, which every user of the
machine can read. The setup token, an OIDC client secret and scrobbler keys go
into `environmentFile` instead, kept by whatever manages your secrets.

The account has to be able to read the music folders, and to write into those
that receive [uploads](operations.md#receiving-files). Put it in a group that
can, with `users.users.waveflow.extraGroups`, rather than widening the folders.

On the first start, the setup token is in `/var/lib/waveflow-server/setup-token`
([the first account](operations.md#the-first-account-needs-the-setup-token)).
Back up `waveflow.db` and `instance.key` from the data directory together
([why](operations.md#back-up-two-files-together)).

The module opens no port in the firewall. With the default bind, put a reverse
proxy in front ([behind a reverse proxy](operations.md#behind-a-reverse-proxy-generally));
`services.caddy` or `services.nginx` does it in a few lines.

## When a lock file changes

The sandbox lets a build reach the network only through a fixed-output
derivation, whose result is held to a hash written in advance. Two of the
package's inputs are fetched that way, and their hashes sit at the top of
[`nix/package.nix`](../../nix/package.nix):

| What changed | Which hash |
|---|---|
| `webapp/bun.lock` | `webappDependencies.outputHash` |
| The `waveflow-core` tag in `Cargo.toml` | `cargoLock.outputHashes."waveflow-core-<version>"`, whose key names the crate's version as `Cargo.lock` does |

Any other change to `Cargo.lock` asks for nothing: each crate from crates.io is
fetched by the checksum the lock file already holds.

A hash left behind fails the Nix workflow with `hash mismatch in fixed-output
derivation`, and the line under it, `got: sha256-…`, is the value to write in.
Locally, `nix build .#waveflow-server` says the same.

The web client's dependencies are downloaded for both Linux architectures at
once (`--cpu=x64 --cpu=arm64`), so one hash holds on either, and either kind of
machine can produce it.

## Updating the flake's own inputs

`nix flake update` moves nixpkgs and rust-overlay to their latest commits and
rewrites `flake.lock`. The compiler does not move with them: rust-overlay
builds the exact version `rust-toolchain.toml` names, so a compiler bump stays
the one commit described there.
