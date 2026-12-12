use super::access::normalize_public_url;
use super::access::parse_proxy_addresses;
use super::from_env::DEFAULT_DB_ACQUIRE_TIMEOUT_MS;
use super::metadata::parse_metadata_providers;
use super::{limits::validate_canvas, CanvasLimits};
use super::{limits::validate_uploads, UploadLimits};
use super::{scrobbling::parse_destinations, DEFAULT_SCROBBLE_DESTINATION};
use super::{update_check::parse_policy, update_check::validate_base_url, UpdateCheckPolicy};
use std::path::PathBuf;
use std::time::Duration;

fn workable() -> UploadLimits {
    UploadLimits {
        max_file_bytes: 1024 * 1024,
        library_quota_bytes: 4 * 1024 * 1024,
        chunk_bytes: 64 * 1024,
        batch_limit: 8,
        sessions_per_user: 2,
        session_ttl: Duration::from_secs(3600),
    }
}

/// RFC-017 decision 2: addresses and blocks alike, and a typo refuses to boot.
#[test]
fn trusted_proxies_are_read_strictly() {
    assert!(parse_proxy_addresses("").unwrap().is_empty());
    let proxies = parse_proxy_addresses(" 10.0.0.0/8, 192.168.1.5 , ::1 ").unwrap();
    assert_eq!(proxies.len(), 3);
    assert!(proxies[0].contains(&"10.1.2.3".parse::<std::net::IpAddr>().unwrap()));
    assert!(proxies[1].contains(&"192.168.1.5".parse::<std::net::IpAddr>().unwrap()));
    assert!(!proxies[1].contains(&"192.168.1.6".parse::<std::net::IpAddr>().unwrap()));
    let mapped = parse_proxy_addresses("::ffff:10.0.0.5").unwrap();
    assert!(mapped[0].contains(&"10.0.0.5".parse::<std::net::IpAddr>().unwrap()));
    assert!(parse_proxy_addresses("10.0.0.0/33").is_err());
    assert!(parse_proxy_addresses("proxy.local").is_err());
}

/// RFC-011 decision 3: empty is off, and every typo refuses to boot rather
/// than starting enrichment narrower than the operator wrote.
#[test]
fn metadata_providers_are_read_strictly() {
    use crate::remote::enrichment::Provider;

    assert_eq!(parse_metadata_providers("", false, false).unwrap(), []);
    assert_eq!(parse_metadata_providers(" , ", false, false).unwrap(), []);
    assert_eq!(
        parse_metadata_providers(" lastfm ", true, false).unwrap(),
        [Provider::LastFm]
    );
    // No key ships in the binary: naming the provider without one is a
    // misconfiguration, not a quiet off.
    assert!(parse_metadata_providers("lastfm", false, false).is_err());
    assert!(parse_metadata_providers("lastfm,lastfm", true, false).is_err());
    assert!(parse_metadata_providers("last.fm", true, false).is_err());
    // Deezer asks for no key, so none is required of it.
    assert_eq!(
        parse_metadata_providers("lastfm, deezer", true, false).unwrap(),
        [Provider::LastFm, Provider::Deezer]
    );
    assert_eq!(
        parse_metadata_providers("deezer", false, false).unwrap(),
        [Provider::Deezer]
    );
    // TheAudioDB asks for a key of its own (RFC-014 decision 1), and the
    // Last.fm one does not stand in for it.
    assert!(parse_metadata_providers("theaudiodb", true, false).is_err());
    assert_eq!(
        parse_metadata_providers("deezer, theaudiodb", false, true).unwrap(),
        [Provider::Deezer, Provider::TheAudioDb]
    );
}

/// RFC-024 decision 1: the list is the switch, and a typo refuses to boot
/// rather than leaving lyrics quietly off.
#[test]
fn lyrics_providers_are_read_strictly() {
    use crate::remote::lrclib::LyricsProvider;

    assert_eq!(super::metadata::parse_lyrics_providers("").unwrap(), []);
    assert_eq!(super::metadata::parse_lyrics_providers(" , ").unwrap(), []);
    assert_eq!(
        super::metadata::parse_lyrics_providers(" lrclib ").unwrap(),
        [LyricsProvider::Lrclib]
    );
    assert!(super::metadata::parse_lyrics_providers("lrclib,lrclib").is_err());
    assert!(super::metadata::parse_lyrics_providers("lrclib.net").is_err());
    // An artist provider is not a lyrics provider.
    assert!(super::metadata::parse_lyrics_providers("lastfm").is_err());
}

#[test]
fn upload_limits_that_contradict_each_other_are_refused() {
    assert!(validate_uploads(&workable()).is_ok());

    // A fragment bigger than the largest file it could belong to.
    let mut oversized_chunk = workable();
    oversized_chunk.chunk_bytes = oversized_chunk.max_file_bytes + 1;
    assert!(validate_uploads(&oversized_chunk).is_err());

    // A file bigger than the whole library may hold.
    let mut oversized_file = workable();
    oversized_file.max_file_bytes = oversized_file.library_quota_bytes + 1;
    assert!(validate_uploads(&oversized_file).is_err());

    // And a fragment this platform could not turn into a body ceiling. The
    // fallback for that conversion must never be "no ceiling", so the value
    // has to be refused before it reaches one.
    if usize::try_from(i64::MAX).is_err() {
        let mut unrepresentable = workable();
        unrepresentable.chunk_bytes = i64::MAX;
        unrepresentable.max_file_bytes = i64::MAX;
        unrepresentable.library_quota_bytes = i64::MAX;
        assert!(validate_uploads(&unrepresentable).is_err());
    }
}

#[test]
fn canvas_limits_that_contradict_each_other_are_refused() {
    let workable = CanvasLimits {
        max_bytes: 256 * 1024,
        max_duration_secs: 15,
        library_quota_bytes: 1024 * 1024,
    };
    assert!(validate_canvas(&workable).is_ok());

    // A single canvas larger than the whole library may hold: the first one
    // placed would be refused by a quota it can never fit under, which is a
    // misconfiguration rather than a verdict.
    let mut oversized = workable;
    oversized.max_bytes = oversized.library_quota_bytes + 1;
    assert!(validate_canvas(&oversized).is_err());

    // And a ceiling this platform cannot represent, for the same reason the
    // upload chunk size is refused: every fallback for a ceiling is wrong.
    if usize::try_from(i64::MAX).is_err() {
        let unrepresentable = CanvasLimits {
            max_bytes: i64::MAX,
            max_duration_secs: 15,
            library_quota_bytes: i64::MAX,
        };
        assert!(validate_canvas(&unrepresentable).is_err());
    }
}

#[test]
fn public_url_is_reduced_to_a_safe_http_origin() {
    assert_eq!(
        normalize_public_url("https://music.example.com:8443/").unwrap(),
        "https://music.example.com:8443"
    );
    for invalid in [
        "ftp://music.example.com",
        "https://user:secret@music.example.com",
        "https://music.example.com/waveflow",
        "https://music.example.com?token=secret",
    ] {
        assert!(normalize_public_url(invalid).is_err(), "{invalid}");
    }
}

/// A destination that cannot be used is never quoted back.
///
/// `validate_destination` refuses a URL carrying credentials, so the value
/// this error branch is most likely to be holding is precisely the one that
/// must not be printed — and a startup error goes to a log, a terminal, and
/// whatever a person pastes into an issue. The repository's rule about
/// secrets has no exception for an error path.
///
/// It used to live in `tests/scrobbling/` against `initialize`, which is
/// where the guard used to be. Named destinations moved the refusal here,
/// to the reading of the variable, and the test follows the guard rather
/// than staying where it was and passing for another reason.
#[test]
fn a_refused_destination_is_never_quoted_back_with_its_credentials() {
    // A private host, so the plaintext rule lets this through and the
    // credential rule is what refuses it. That is the path carrying a
    // password.
    let refused = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "house=http://wf-user:hunter2@10.0.0.2",
        true,
    )
    .expect_err("a destination carrying credentials must be refused");
    let said = format!("{refused:#}");

    // **Named, never quoted.** An earlier version of this loop put the
    // secret and the whole error into the assertion message, and CodeQL was
    // right to call that a cleartext write of a credential — in the one
    // test whose entire subject is that credentials must not be written.
    // What a failure here needs to say is *which* part came back, not the
    // part itself.
    for (part, secret) in [
        ("the password", "hunter2"),
        ("the account", "wf-user"),
        ("the host", "10.0.0.2"),
    ] {
        assert!(
            !said.contains(secret),
            "the startup error quoted {part} back from the destination"
        );
    }
    // And it still says enough to be fixed by the person who typed it:
    // which variable, which name, and what was wrong with it. Printing
    // `said` is safe here and only here — the loop above has just
    // established that it carries none of the three.
    assert!(
        said.contains("credentials"),
        "the error must name the fault: {said}"
    );
    assert!(
        said.contains("house") && said.contains("WAVEFLOW_SCROBBLE_MALOJA_URL"),
        "the error must name the entry that is wrong: {said}"
    );

    // **And a password containing `=` does not become the name.** The first
    // version of the parser split on the first `=` wherever it fell, so
    // this entry became the name `http://wf-user:pa` and the address
    // `ss@10.0.0.2` — and the name is what the refusal quotes back. Half a
    // password in a startup log, from the one paragraph that promises the
    // opposite. Nothing about the shape of this entry is unusual; `=` is an
    // ordinary character in a generated password.
    let refused = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "http://wf-user:pa=ss@10.0.0.2",
        true,
    )
    .expect_err("a destination carrying credentials must be refused");
    let said = format!("{refused:#}");
    for (part, secret) in [
        ("the password", "pa=ss"),
        ("part of the password", "pa"),
        ("the account", "wf-user"),
        ("the host", "10.0.0.2"),
    ] {
        assert!(
            !said.contains(secret),
            "the startup error quoted {part} back from the destination"
        );
    }
    assert!(
        said.contains("credentials"),
        "the error must still name the fault"
    );
}

/// A mistyped *name* is still reported by name.
///
/// The guard above reads an entry as a bare address whenever the text
/// before the `=` could not be a name. That must not swallow the ordinary
/// typo it exists beside: a name with a space in it carries neither `:` nor
/// `/`, so it is still a name, and the operator is told which one.
#[test]
fn a_mistyped_name_is_still_named_in_the_refusal() {
    let refused = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "al ice=https://host/alice",
        false,
    )
    .expect_err("a name with a space must be refused");
    let said = format!("{refused:#}");
    assert!(said.contains("al ice"), "{said}");
}

/// Two spellings of one machine are one destination.
///
/// The trailing slash is the one an editor adds without anybody deciding
/// to, and a fingerprint that moved with it would break every link on a
/// server at the first restart after a configuration tidy-up.
#[test]
fn a_trailing_slash_does_not_move_a_destination() {
    let bare = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "https://host/maloja",
        false,
    )
    .expect("a valid destination");
    let slashed = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "https://host/maloja/",
        false,
    )
    .expect("a valid destination");
    assert_eq!(bare[0].fingerprint, slashed[0].fingerprint);

    // And the path is *part* of the identity, unlike an origin. Two tenants
    // on one host are two destinations, and giving them one fingerprint
    // would let the identity guard wave through the likeliest move there
    // is.
    let other_tenant = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "https://host/maloja-two",
        false,
    )
    .expect("a valid destination");
    assert_ne!(bare[0].fingerprint, other_tenant[0].fingerprint);
}

/// A recipient may carry several instances, and neither name nor address
/// may repeat.
#[test]
fn a_recipient_carries_several_instances_each_named_once() {
    let declared = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "alice=https://host/alice, bob=https://host/bob",
        false,
    )
    .expect("two instances");
    assert_eq!(declared.len(), 2);
    assert_eq!(declared[0].name, "alice");
    assert_eq!(declared[1].name, "bob");

    // A bare URL is the shorthand for one instance called `default`, so the
    // two spellings produce the same row and adding a second instance later
    // does not rename the first.
    let shorthand = parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "https://host/alice",
        false,
    )
    .expect("one instance");
    assert_eq!(shorthand[0].name, DEFAULT_SCROBBLE_DESTINATION);

    // Two names for one machine would give a member two links to keep in
    // step with one profile, and each would look like a separate
    // destination in every counter.
    assert!(parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "alice=https://host/alice, ALICE=https://host/alice/",
        false,
    )
    .is_err());

    // And one name for two machines is not a configuration either.
    assert!(parse_destinations(
        crate::services::ScrobbleProvider::Maloja,
        "WAVEFLOW_SCROBBLE_MALOJA_URL",
        "alice=https://host/alice, alice=https://host/bob",
        false,
    )
    .is_err());
}

/// A name that cannot be a path segment is refused where it is written.
#[test]
fn a_destination_name_is_bounded_by_what_crosses_a_path() {
    for refused in [
        ".",
        "..",
        "al ice",
        "alice/bob",
        "alice%2f",
        "",
        &"a".repeat(65),
    ] {
        assert!(
            parse_destinations(
                crate::services::ScrobbleProvider::Maloja,
                "WAVEFLOW_SCROBBLE_MALOJA_URL",
                &format!("{refused}=https://host/alice"),
                false,
            )
            .is_err(),
            "{refused:?} must not become a path segment"
        );
    }
    for accepted in ["alice", "a-b_c.d", "ALICE2", &"a".repeat(64)] {
        assert!(
            parse_destinations(
                crate::services::ScrobbleProvider::Maloja,
                "WAVEFLOW_SCROBBLE_MALOJA_URL",
                &format!("{accepted}=https://host/alice"),
                false,
            )
            .is_ok(),
            "{accepted:?} must be usable"
        );
    }
}

/// The test fixture waits longer for a cold database than a deployment.
///
/// `Database::open` creates the file and establishes the connection the
/// migrations run on, and a test target boots one whole server per test,
/// so several cold databases are created at once on a machine that is
/// also compiling. Three targets — uploads, media, scrobbling — have each
/// failed that acquire on the Windows runner at different times, naming
/// whichever test was unlucky and looking like three unrelated flakes.
///
/// Pinned because the repair is one literal wide: a later tidy-up that
/// gives the fixture the production budget back restores a lottery whose
/// losing ticket is drawn in a different file every time.
#[test]
fn the_test_fixture_waits_longer_for_a_cold_database_than_a_deployment() {
    let fixture = super::Config::for_data_dir(std::path::PathBuf::from("data"));
    let deployment = Duration::from_millis(DEFAULT_DB_ACQUIRE_TIMEOUT_MS);
    assert!(
        fixture.db_acquire_timeout > deployment,
        "the fixture waits {:?}, a deployment {deployment:?} — a test boots a server per \
         test and must not inherit a budget tuned for one warm server",
        fixture.db_acquire_timeout
    );
}

/// `WAVEFLOW_SUBSONIC_LEGACY_CLIENTS`: names trimmed, empty entries dropped,
/// and the spelling kept as written, because it is compared exactly with `c`.
#[test]
fn legacy_clients_are_a_trimmed_list_defaulting_to_dsub() {
    use super::from_env::{default_legacy_clients, parse_client_list};

    assert_eq!(default_legacy_clients(), ["DSub"]);
    assert_eq!(
        super::Config::for_data_dir(std::path::PathBuf::from("data")).subsonic_legacy_clients,
        default_legacy_clients(),
        "the suite answers DSub the way a deployment does"
    );
    // Set and empty is a list of nobody, which is how an operator answers
    // DSub in full; it must not fall back to the default.
    assert!(parse_client_list("").is_empty());
    assert!(parse_client_list(" , ,").is_empty());
    assert_eq!(
        parse_client_list(" DSub , Subsonic Android,,audinaut "),
        ["DSub", "Subsonic Android", "audinaut"]
    );
}

/// A standalone download ships FFmpeg beside the executable: found there when
/// nothing names one, never preferred over a setting, and never mistaken for
/// a directory that happens to share the name.
#[test]
fn ffmpeg_beside_the_executable_is_found_after_the_setting_and_before_path() {
    use super::tools::resolve_tool;

    let beside = tempfile::tempdir().unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;

    // Nothing beside the binary: the bare name, for `PATH` to resolve, as
    // every install before the standalone download did.
    assert_eq!(
        resolve_tool(None, "ffmpeg", Some(beside.path())),
        PathBuf::from("ffmpeg")
    );
    assert_eq!(resolve_tool(None, "ffmpeg", None), PathBuf::from("ffmpeg"));

    // A directory is not a sidecar.
    std::fs::create_dir(beside.path().join(format!("ffprobe{suffix}"))).unwrap();
    assert_eq!(
        resolve_tool(None, "ffprobe", Some(beside.path())),
        PathBuf::from("ffprobe")
    );

    let sidecar = beside.path().join(format!("ffmpeg{suffix}"));
    std::fs::write(&sidecar, b"").unwrap();
    assert_eq!(resolve_tool(None, "ffmpeg", Some(beside.path())), sidecar);

    // The setting still wins over the archive's own copy.
    assert_eq!(
        resolve_tool(
            Some("/opt/ffmpeg/bin/ffmpeg".into()),
            "ffmpeg",
            Some(beside.path())
        ),
        PathBuf::from("/opt/ffmpeg/bin/ffmpeg")
    );
}

/// The directory searched is the one holding the running binary — here, the
/// test executable itself.
#[test]
fn the_sidecar_directory_is_the_running_executables() {
    let executable = std::env::current_exe().unwrap();
    let directory = super::tools::executable_dir().unwrap();
    assert!(directory.join(executable.file_name().unwrap()).is_file());
}

/// The variables of one imagined environment, for `laptop::resolve`.
fn lookup<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + 'a {
    move |name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| std::ffi::OsString::from(value))
    }
}

/// Without `WAVEFLOW_LAPTOP`, nothing moves: the systemd unit that relies on
/// `./data` and the 10 GiB cache, and sets nothing, keeps both — even with a
/// `HOME` and a `LOCALAPPDATA` that laptop mode would have used.
#[test]
fn an_installed_server_keeps_its_defaults() {
    use super::laptop::{resolve, Platform, DEFAULT_TRANSCODE_CACHE_MAX_BYTES};

    for platform in [Platform::Windows, Platform::MacOs, Platform::Unix] {
        for vars in [
            &[][..],
            &[
                ("HOME", "/home/ada"),
                ("LOCALAPPDATA", r"C:\Users\ada\AppData\Local"),
            ][..],
            &[("WAVEFLOW_LAPTOP", "false"), ("HOME", "/home/ada")][..],
        ] {
            let resolved = resolve(lookup(vars), platform).unwrap();
            assert!(!resolved.laptop);
            assert_eq!(resolved.data_dir, PathBuf::from("data"));
            assert_eq!(
                resolved.transcode_cache_max_bytes,
                DEFAULT_TRANSCODE_CACHE_MAX_BYTES
            );
        }
    }
    assert_eq!(DEFAULT_TRANSCODE_CACHE_MAX_BYTES, 10_737_418_240);
}

/// Laptop mode keeps its data in the system's application-data folder, the
/// local one on Windows, and its transcode cache at 2 GiB.
#[test]
fn laptop_mode_moves_the_data_to_the_os_folder_and_shrinks_the_cache() {
    use super::laptop::{resolve, Platform, LAPTOP_TRANSCODE_CACHE_MAX_BYTES};

    let local = r"C:\Users\ada\AppData\Local";
    let cases = [
        (
            Platform::Windows,
            vec![
                ("LOCALAPPDATA", local),
                ("APPDATA", r"C:\Users\ada\AppData\Roaming"),
            ],
            PathBuf::from(local).join("WaveFlow Server"),
        ),
        (
            Platform::MacOs,
            vec![("HOME", "/Users/ada")],
            PathBuf::from("/Users/ada/Library/Application Support/WaveFlow Server"),
        ),
        (
            Platform::Unix,
            vec![("HOME", "/home/ada"), ("XDG_DATA_HOME", "/data/ada")],
            PathBuf::from("/data/ada/waveflow-server"),
        ),
        (
            Platform::Unix,
            vec![("HOME", "/home/ada")],
            PathBuf::from("/home/ada/.local/share/waveflow-server"),
        ),
        // The XDG specification ignores a relative value, and so does this.
        (
            Platform::Unix,
            vec![("HOME", "/home/ada"), ("XDG_DATA_HOME", "relative/share")],
            PathBuf::from("/home/ada/.local/share/waveflow-server"),
        ),
    ];
    for (platform, mut vars, expected) in cases {
        vars.push(("WAVEFLOW_LAPTOP", "true"));
        let resolved = resolve(lookup(&vars), platform).unwrap();
        assert!(resolved.laptop);
        assert_eq!(resolved.data_dir, expected, "{platform:?}");
        assert_eq!(
            resolved.transcode_cache_max_bytes,
            LAPTOP_TRANSCODE_CACHE_MAX_BYTES
        );
    }
    assert_eq!(LAPTOP_TRANSCODE_CACHE_MAX_BYTES, 2_147_483_648);
}

/// Laptop mode changes defaults only: a data directory or a cache size the
/// user set still wins, and an empty data directory left in `laptop.env` is
/// read as unset rather than as the working directory.
#[test]
fn laptop_mode_yields_to_every_variable_set_explicitly() {
    use super::laptop::{resolve, Platform, LAPTOP_TRANSCODE_CACHE_MAX_BYTES};

    let vars = [
        ("WAVEFLOW_LAPTOP", "true"),
        ("HOME", "/home/ada"),
        ("WAVEFLOW_DATA_DIR", "/srv/music-data"),
        ("WAVEFLOW_TRANSCODE_CACHE_MAX_BYTES", "123456"),
    ];
    let resolved = resolve(lookup(&vars), Platform::Unix).unwrap();
    assert_eq!(resolved.data_dir, PathBuf::from("/srv/music-data"));
    assert_eq!(resolved.transcode_cache_max_bytes, 123_456);

    let left_empty = [
        ("WAVEFLOW_LAPTOP", "true"),
        ("HOME", "/home/ada"),
        ("WAVEFLOW_DATA_DIR", ""),
    ];
    let resolved = resolve(lookup(&left_empty), Platform::Unix).unwrap();
    assert_eq!(
        resolved.data_dir,
        PathBuf::from("/home/ada/.local/share/waveflow-server")
    );
    assert_eq!(
        resolved.transcode_cache_max_bytes,
        LAPTOP_TRANSCODE_CACHE_MAX_BYTES
    );

    // An explicit data directory needs no home to resolve against.
    let no_home = [("WAVEFLOW_LAPTOP", "1"), ("WAVEFLOW_DATA_DIR", "/srv/d")];
    assert!(resolve(lookup(&no_home), Platform::Windows).is_ok());
}

/// No silent fall-back to `./data`, which for a double-clicked binary is the
/// Downloads folder, and no flag quietly read as off.
#[test]
fn laptop_mode_refuses_what_it_cannot_resolve() {
    use super::laptop::{resolve, Platform};

    let windows = resolve(lookup(&[("WAVEFLOW_LAPTOP", "true")]), Platform::Windows)
        .unwrap_err()
        .to_string();
    assert!(windows.contains("LOCALAPPDATA"), "{windows}");
    assert!(windows.contains("WAVEFLOW_DATA_DIR"), "{windows}");
    let unix = resolve(
        lookup(&[("WAVEFLOW_LAPTOP", "true"), ("HOME", "")]),
        Platform::Unix,
    )
    .unwrap_err()
    .to_string();
    assert!(unix.contains("HOME"), "{unix}");

    assert!(resolve(lookup(&[("WAVEFLOW_LAPTOP", "laptop")]), Platform::Unix).is_err());
    assert!(resolve(
        lookup(&[("WAVEFLOW_TRANSCODE_CACHE_MAX_BYTES", "0")]),
        Platform::Unix
    )
    .is_err());
}

/// The template the archive ships switches laptop mode on and sets nothing
/// else: every other setting in it is a commented-out suggestion, so the
/// defaults of laptop mode are what a fresh download runs with.
#[test]
fn the_shipped_laptop_env_switches_laptop_mode_on_and_nothing_else() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("packaging")
        .join("standalone")
        .join(super::LAPTOP_ENV_FILE);
    let file = std::fs::File::open(&path).unwrap();
    let pairs = dotenvy::from_read_iter(file)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(pairs, [("WAVEFLOW_LAPTOP".to_owned(), "true".to_owned())]);

    let text = std::fs::read_to_string(&path).unwrap();
    for suggestion in [
        "# WAVEFLOW_BIND=0.0.0.0:4533",
        "# WAVEFLOW_BIND=127.0.0.1:4534",
        "# WAVEFLOW_DATA_DIR=",
        "# WAVEFLOW_TRANSCODE_CACHE_MAX_BYTES=",
        "# WAVEFLOW_LAPTOP_OPEN_BROWSER=false",
    ] {
        assert!(text.contains(suggestion), "{suggestion} is missing");
    }
}

/// Every suggestion the template carries works once its `#` is removed —
/// the one edit the template asks of its reader. The data folder's examples
/// above all: a Windows path with a space is read literally, backslashes
/// included, and only because it sits between single quotes.
#[test]
fn every_suggestion_in_the_shipped_laptop_env_parses_once_uncommented() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("packaging")
        .join("standalone")
        .join(super::LAPTOP_ENV_FILE);
    let text = std::fs::read_to_string(path).unwrap();
    let mut values = Vec::new();
    for suggestion in text
        .lines()
        .filter_map(|line| line.strip_prefix("# WAVEFLOW_"))
    {
        let line = format!("WAVEFLOW_{suggestion}");
        let parsed = dotenvy::from_read_iter(line.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .unwrap_or_else(|error| panic!("{line}: {error}"));
        values.extend(parsed);
    }
    assert!(values.contains(&(
        "WAVEFLOW_DATA_DIR".to_owned(),
        r"D:\Music Data\WaveFlow Server".to_owned()
    )));
    assert!(values.contains(&(
        "WAVEFLOW_DATA_DIR".to_owned(),
        "/Users/ada/Music Data/WaveFlow Server".to_owned()
    )));
}

/// The same path without its quotes fails the whole file, and the refusal
/// says how to write it rather than only where the parser stopped.
#[test]
fn an_unquoted_windows_path_is_refused_with_the_fix() {
    let line = r"WAVEFLOW_DATA_DIR=D:\Music Data\WaveFlow Server";
    let error = dotenvy::from_read_iter(line.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .unwrap_err();
    let refusal = super::laptop::refusal(std::path::Path::new("laptop.env"), &error);
    assert!(refusal.contains("cannot read laptop.env"), "{refusal}");
    assert!(refusal.contains("between single quotes"), "{refusal}");
    assert!(
        refusal.contains(r"WAVEFLOW_DATA_DIR='D:\Music Data\WaveFlow Server'"),
        "{refusal}"
    );
}

/// The default Last.fm instance every server declares is Last.fm switched off
/// when there is no application, and says nothing at boot; one the operator
/// named is worth a warning, and an application silences it.
#[test]
fn only_a_last_fm_destination_the_operator_named_is_reported_without_an_application() {
    let mut config = super::Config::for_data_dir(PathBuf::from("data"));
    assert!(config
        .destinations
        .iter()
        .any(|destination| destination.provider == crate::services::ScrobbleProvider::LastFm));
    assert_eq!(config.lastfm_destinations_without_application().count(), 0);

    config.lastfm_url_declared = true;
    let reported: Vec<_> = config
        .lastfm_destinations_without_application()
        .map(|destination| (destination.provider, destination.name.as_str()))
        .collect();
    assert_eq!(
        reported,
        vec![(
            crate::services::ScrobbleProvider::LastFm,
            DEFAULT_SCROBBLE_DESTINATION
        )]
    );

    config.lastfm = Some(super::LastFmApplication {
        api_key: "key".to_owned(),
        secret: "secret".to_owned(),
    });
    assert_eq!(config.lastfm_destinations_without_application().count(), 0);
}

/// Laptop mode opens a browser unless told not to; nothing else ever does.
/// A container that inherits `WAVEFLOW_LAPTOP_OPEN_BROWSER=true` from a copied
/// file still has no desktop, and opens nothing.
#[test]
fn only_laptop_mode_opens_a_browser() {
    use super::laptop::{resolve, Platform};

    let home = ("HOME", "/home/ada");
    let opens = |vars: &[(&str, &str)]| resolve(lookup(vars), Platform::Unix).unwrap().open_browser;
    assert!(opens(&[home, ("WAVEFLOW_LAPTOP", "true")]));
    assert!(!opens(&[
        home,
        ("WAVEFLOW_LAPTOP", "true"),
        ("WAVEFLOW_LAPTOP_OPEN_BROWSER", "false"),
    ]));
    assert!(!opens(&[home]));
    assert!(!opens(&[home, ("WAVEFLOW_LAPTOP_OPEN_BROWSER", "true")]));
    assert!(!opens(&[
        home,
        ("WAVEFLOW_LAPTOP", "false"),
        ("WAVEFLOW_LAPTOP_OPEN_BROWSER", "true"),
    ]));
    assert!(resolve(
        lookup(&[
            home,
            ("WAVEFLOW_LAPTOP", "true"),
            ("WAVEFLOW_LAPTOP_OPEN_BROWSER", "never")
        ]),
        Platform::Unix
    )
    .is_err());
    assert!(!crate::Config::for_data_dir("data".into()).laptop_open_browser);
}

#[test]
fn the_update_check_takes_three_policies_and_refuses_the_rest() {
    for (raw, policy) in [
        ("ask", UpdateCheckPolicy::Ask),
        (" ASK ", UpdateCheckPolicy::Ask),
        ("on", UpdateCheckPolicy::On),
        ("true", UpdateCheckPolicy::On),
        ("off", UpdateCheckPolicy::Off),
        ("0", UpdateCheckPolicy::Off),
    ] {
        assert_eq!(parse_policy(raw).unwrap(), policy, "{raw:?}");
    }
    for raw in ["", "maybe", "onn", "auto"] {
        assert!(parse_policy(raw).is_err(), "{raw:?}");
    }
}

#[test]
fn the_update_address_is_https_or_plain_on_loopback_only() {
    assert_eq!(
        validate_base_url("https://download.waveflow.app/server/").unwrap(),
        "https://download.waveflow.app/server"
    );
    assert!(validate_base_url("http://127.0.0.1:8080/server").is_ok());
    assert!(validate_base_url("http://[::1]/server").is_ok());
    assert!(validate_base_url("http://localhost/server").is_ok());
    for raw in [
        "http://download.waveflow.app/server",
        "http://10.0.0.2/server",
        "ftp://download.waveflow.app/server",
        "file:///etc/passwd",
        "download.waveflow.app/server",
    ] {
        assert!(validate_base_url(raw).is_err(), "{raw}");
    }
}

/// RFC-032 decision 2: every field by default, a subset when named, and a
/// typo or a repeat refuses to boot.
#[test]
fn musicbrainz_fields_are_read_strictly() {
    use super::MusicBrainzFields;
    assert_eq!(
        MusicBrainzFields::parse("").unwrap(),
        MusicBrainzFields::ALL
    );
    assert_eq!(
        MusicBrainzFields::parse(" , ").unwrap(),
        MusicBrainzFields::ALL
    );
    assert_eq!(
        MusicBrainzFields::parse(" dates ,covers").unwrap(),
        MusicBrainzFields {
            genres: false,
            dates: true,
            covers: true,
            credits: false,
        }
    );
    assert!(MusicBrainzFields::parse("genres,genres").is_err());
    assert!(MusicBrainzFields::parse("genre").is_err());
    assert!(MusicBrainzFields::parse("Genres").is_err());
    // Unset is the default; bytes that are not UTF-8 never become it.
    assert_eq!(
        MusicBrainzFields::from_env(Err(std::env::VarError::NotPresent)).unwrap(),
        MusicBrainzFields::ALL
    );
    assert!(
        MusicBrainzFields::from_env(Err(std::env::VarError::NotUnicode(
            std::ffi::OsString::from("genres")
        )))
        .is_err()
    );
    assert_eq!(
        MusicBrainzFields::from_env(Ok("dates".to_owned())).unwrap(),
        MusicBrainzFields {
            genres: false,
            dates: true,
            covers: false,
            credits: false,
        }
    );
}

/// RFC-032 decision 2: off through an upgrade, and the timeout bounded like
/// the radio directory's.
#[test]
fn musicbrainz_starts_off_and_bounds_its_timeout() {
    let settings = super::MusicBrainzSettings::off();
    assert!(!settings.enabled);
    assert_eq!(settings.fields, super::MusicBrainzFields::ALL);
    assert!(settings.validate().is_ok());
    for seconds in [0, 121] {
        let settings = super::MusicBrainzSettings {
            request_timeout: Duration::from_secs(seconds),
            ..super::MusicBrainzSettings::off()
        };
        assert!(settings.validate().is_err(), "{seconds} s was accepted");
    }
    let longest = super::MusicBrainzSettings {
        request_timeout: super::MusicBrainzSettings::MAX_REQUEST_TIMEOUT,
        ..super::MusicBrainzSettings::off()
    };
    assert!(longest.validate().is_ok());
}

/// RFC-033, step 3: workers on build the client, MusicBrainz's own switch off
/// or not, and the operator's fields and timeout carry over.
#[test]
fn the_musicbrainz_client_is_built_for_workers_too() {
    let mut config = super::Config::for_data_dir(PathBuf::from("data"));
    assert!(!config.musicbrainz_client().enabled);
    config.workers.enabled = true;
    config.musicbrainz.request_timeout = Duration::from_secs(30);
    let client = config.musicbrainz_client();
    assert!(client.enabled);
    assert!(!config.musicbrainz.enabled);
    assert_eq!(client.request_timeout, Duration::from_secs(30));
    config.workers.enabled = false;
    config.musicbrainz.enabled = true;
    assert!(config.musicbrainz_client().enabled);
}
