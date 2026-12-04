# The server, built as the release is: the web client first, into
# webapp/dist, then cargo, whose build.rs embeds that folder.
#
# Three hashes stand for what the sandbox downloads. When `nix build` fails
# with "hash mismatch", it prints the right value under "got:": copy it here.
#
#   - `webappDependencies.outputHash`: every change to webapp/bun.lock.
#   - `cargoLock.outputHashes."waveflow-core-<version>"`: every change of the
#     waveflow-core tag in Cargo.toml. The key carries the crate's version as
#     Cargo.lock names it, so a bump renames the key too.
#   - Nothing else for Cargo.lock: every crate from crates.io is fetched by the
#     checksum the lock file already holds.
#
# The Nix workflow builds this on every pull request that touches one of them,
# so a hash left behind fails there rather than for a user.
{
  lib,
  stdenvNoCC,
  makeRustPlatform,
  rust-bin,
  bun,
  nodejs,
  makeWrapper,
  ffmpeg-headless,
  sqlite,
}:

let
  cargoToml = lib.importTOML ../Cargo.toml;
  version = cargoToml.package.version;

  toolchain = rust-bin.fromRustupToolchainFile ../rust-toolchain.toml;
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };

  # What the build reads, and nothing else: a change to the docs or the tests
  # leaves the store path, and so the build, as it was. A local node_modules or
  # dist is left out whether git ignores it or not.
  webappFiles = lib.fileset.difference ../webapp (
    lib.fileset.unions [
      (lib.fileset.maybeMissing ../webapp/node_modules)
      (lib.fileset.maybeMissing ../webapp/dist)
      ../webapp/e2e
    ]
  );

  # webapp/node_modules, downloaded once by bun from webapp/bun.lock. A
  # fixed-output derivation is the one kind of build the sandbox lets reach the
  # network, because its result is checked against the hash below.
  #
  # `--os` and `--cpu` install the native packages (Rolldown's bindings, the
  # TypeScript compiler, Biome) of both systems the flake builds for, not only
  # the building machine's: the result is the same bytes on x86_64 and aarch64,
  # so one hash covers both, and a machine of either kind can check it. A new
  # system in flake.nix needs its `--cpu` here. `--ignore-scripts`: nothing
  # here needs an install script, and one would be code from the network run
  # inside the build.
  webappDependencies = stdenvNoCC.mkDerivation {
    pname = "waveflow-server-webapp-dependencies";
    inherit version;
    src = lib.fileset.toSource {
      root = ../webapp;
      fileset = lib.fileset.unions [
        ../webapp/package.json
        ../webapp/bun.lock
      ];
    };
    nativeBuildInputs = [ bun ];
    dontConfigure = true;
    buildPhase = ''
      runHook preBuild
      export HOME="$TMPDIR"
      bun install \
        --frozen-lockfile \
        --ignore-scripts \
        --no-progress \
        --backend=copyfile \
        --os=linux \
        --cpu=x64 \
        --cpu=arm64
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      mkdir -p "$out"
      cp -R node_modules "$out/"
      runHook postInstall
    '';
    # A fixed output may not point into the store: patching the shebangs here
    # would make it, so the web client's build does that on its own copy.
    dontFixup = true;
    impureEnvVars = lib.fetchers.proxyImpureEnvVars;
    outputHashMode = "recursive";
    outputHashAlgo = "sha256";
    outputHash = "sha256-VdVF0Ziw/cHsnFXg1rAuvgG9tvsmASRo2nul/nefVy4=";
  };

  # webapp/dist, built offline from the dependencies above.
  webapp = stdenvNoCC.mkDerivation {
    pname = "waveflow-server-webapp";
    inherit version;
    src = lib.fileset.toSource {
      root = ../webapp;
      fileset = webappFiles;
    };
    nativeBuildInputs = [
      bun
      nodejs
    ];
    dontConfigure = true;
    buildPhase = ''
      runHook preBuild
      export HOME="$TMPDIR"
      cp -R ${webappDependencies}/node_modules node_modules
      chmod -R u+w node_modules
      patchShebangs node_modules
      bun run build
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      cp -R dist "$out"
      runHook postInstall
    '';
  };
in
rustPlatform.buildRustPackage {
  pname = "waveflow-server";
  inherit version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../build.rs
      ../src
      ../migrations-v2
      # The /reference page compiles its script in.
      ../assets/scalar
      webappFiles
    ];
  };

  cargoLock = {
    lockFile = ../Cargo.lock;
    outputHashes = {
      "waveflow-core-2.4.0" = "sha256-7T2JZFpuhwVN8ZkWIg+z6OfiH6jKmlhuN2Mu08i/LkQ=";
    };
  };

  nativeBuildInputs = [ makeWrapper ];
  # sqlx's `sqlite` feature links the system's libsqlite3 (`-lsqlite3`) rather
  # than compiling one in.
  buildInputs = [ sqlite ];

  # build.rs stages webapp/dist when it holds an index.html, and a placeholder
  # page otherwise: the client goes in before cargo runs.
  preBuild = ''
    cp -R ${webapp} webapp/dist
  '';

  # CI runs the suite on every pull request (ci-rust.yml), on the same
  # compiler. Running it here would double a long build for no new answer.
  doCheck = false;

  # The server runs `ffmpeg` and `ffprobe` (src/config/tools.rs): a setting
  # names them, else they sit beside the executable, else `PATH` finds them.
  # The wrapper sets the two settings to the FFmpeg of this closure, only when
  # the environment has not: an operator's own build still wins.
  postInstall = ''
    wrapProgram "$out/bin/waveflow-server" \
      --set-default WAVEFLOW_FFMPEG_PATH ${lib.getExe' ffmpeg-headless "ffmpeg"} \
      --set-default WAVEFLOW_FFPROBE_PATH ${lib.getExe' ffmpeg-headless "ffprobe"}
  '';

  passthru = {
    inherit webapp webappDependencies;
  };

  meta = {
    description = cargoToml.package.description;
    homepage = cargoToml.package.homepage;
    changelog = "https://github.com/InstaZDLL/waveflow-server/blob/v${version}/CHANGELOG.md";
    license = lib.licenses.agpl3Only;
    platforms = lib.platforms.linux;
    mainProgram = "waveflow-server";
  };
}
