//! Unit tests of the walk's rules: exclusions, ignore files, scopes, and what
//! counts as missing.

use super::{built_in_exclusion, load_rules, Rules, Walked, IGNORE_FILE, MAX_IGNORE_BYTES};

/// RFC-021 decision 1: what is left out by name, below the root only, and
/// the one dot folder that is not.
#[test]
fn built_in_exclusions_spare_the_folder_uploads_land_in() {
    use std::ffi::OsStr;
    for name in [
        ".hidden",
        "._Track.flac",
        ".Trash-1000",
        "@eaDir",
        "#recycle",
        "$Recycle.Bin",
        "System Volume Information",
        "LOST+FOUND",
    ] {
        assert!(built_in_exclusion(OsStr::new(name), 1, true), "{name}");
    }
    assert!(!built_in_exclusion(OsStr::new("Album"), 1, true));
    assert!(!built_in_exclusion(OsStr::new("eaDir"), 1, true));
    // Received files: kept directly under the root, and only there.
    assert!(!built_in_exclusion(
        OsStr::new(".waveflow-managed"),
        1,
        true
    ));
    assert!(built_in_exclusion(OsStr::new(".waveflow-managed"), 2, true));
    assert!(built_in_exclusion(
        OsStr::new(".waveflow-managed"),
        1,
        false
    ));
}

/// RFC-021 decision 1: an empty file excludes its folder except at the
/// root, and a file the walk cannot use says why.
#[test]
fn ignore_files_are_read_as_the_rfc_says() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    assert!(matches!(load_rules(dir, false), Rules::None));

    std::fs::write(dir.join(IGNORE_FILE), " \n\t\n").unwrap();
    assert!(matches!(load_rules(dir, false), Rules::ExcludeAll));
    assert!(
        matches!(load_rules(dir, true), Rules::None),
        "an empty file at the root must exclude nothing"
    );

    std::fs::write(dir.join(IGNORE_FILE), "# scans\n*.wav\n!Keep.wav\n").unwrap();
    let Rules::Matcher(rules) = load_rules(dir, false) else {
        panic!("a valid file is a matcher");
    };
    assert!(rules.matched(dir.join("Drop.wav"), false).is_ignore());
    assert!(rules.matched(dir.join("Keep.wav"), false).is_whitelist());

    std::fs::write(dir.join(IGNORE_FILE), "[z-a]\n").unwrap();
    assert!(matches!(load_rules(dir, false), Rules::Unusable(_)));

    std::fs::write(
        dir.join(IGNORE_FILE),
        vec![b'#'; MAX_IGNORE_BYTES as usize + 1],
    )
    .unwrap();
    assert!(matches!(load_rules(dir, false), Rules::Unusable(_)));

    std::fs::remove_file(dir.join(IGNORE_FILE)).unwrap();
    std::fs::create_dir(dir.join(IGNORE_FILE)).unwrap();
    assert!(matches!(load_rules(dir, false), Rules::Unusable(_)));
}

/// A track under a folder the walk could not read is not missing, so no
/// file elsewhere may claim it; nor may any track when the walk could not
/// name what it missed.
#[test]
fn a_track_the_walk_could_not_see_is_not_missing() {
    let discovered = std::collections::HashSet::from(["Found/One.wav".to_owned()]);
    let unreadable = vec!["Locked".to_owned()];
    let walked = Walked {
        discovered: &discovered,
        unreadable: &unreadable,
        incomplete: false,
        scope: None,
    };
    assert!(!walked.saw_missing("Found/One.wav"));
    assert!(!walked.saw_missing("Locked/Two.wav"));
    assert!(!walked.saw_missing("Locked"));
    assert!(walked.saw_missing("Lockedness/Three.wav"));
    assert!(walked.saw_missing("Gone/Four.wav"));
    let incomplete = Walked {
        incomplete: true,
        ..walked
    };
    assert!(!incomplete.saw_missing("Gone/Four.wav"));
    // A scoped walk looked in its folders only: a track anywhere else was
    // not looked for, so it was not seen missing.
    let scope = vec!["Gone".to_owned()];
    let scoped = Walked {
        scope: Some(&scope),
        ..walked
    };
    assert!(scoped.saw_missing("Gone/Four.wav"));
    assert!(!scoped.saw_missing("Elsewhere/Five.wav"));
    assert!(!scoped.saw_missing("Goner/Six.wav"));
}

/// A scope is a list of folders a walk can trust, or the whole library.
#[test]
fn a_scope_is_plain_folders_or_the_whole_library() {
    let folders = |list: &[&str]| list.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        super::normalised_scope(&folders(&["b/c", "a", "a/x/y", "b/c/", "bc"])),
        Some(folders(&["a", "b/c", "bc"])),
        "nested folders are covered by their parent, and a prefix is not a parent"
    );
    // A sibling that sorts between a folder and its child: "-", " " and
    // "(" all come before "/".
    assert_eq!(
        super::normalised_scope(&folders(&[
            "Rock/Album",
            "Rock - Live",
            "Rock",
            "Artist (Live)",
            "Artist/Album/CD1"
        ])),
        Some(folders(&[
            "Artist (Live)",
            "Artist/Album/CD1",
            "Rock",
            "Rock - Live"
        ])),
    );
    for whole in [&[""][..], &["a/../b"], &["/etc"], &["a//b"], &["."], &[]] {
        assert_eq!(super::normalised_scope(&folders(whole)), None, "{whole:?}");
    }
    // A `Clips` folder is its parent (RFC-029 decision 3), whatever its case,
    // and at the root it is the whole library. A folder only named like one is
    // not.
    assert_eq!(
        super::normalised_scope(&folders(&[
            "Album/Clips",
            "Other/clips/",
            "Live/Clips Live"
        ])),
        Some(folders(&["Album", "Live/Clips Live", "Other"])),
    );
    assert_eq!(super::normalised_scope(&folders(&["Clips"])), None);
    let many: Vec<String> = (0..=super::MAX_SCOPE_FOLDERS)
        .map(|index| format!("f{index}"))
        .collect();
    assert_eq!(super::normalised_scope(&many), None);
}

/// A tree with a server folder in it: `srv/data/transcode-cache` holds a
/// cached file, `srv/other` a file that is music, and `music` is a library
/// beside them. Canonical paths, so the comparisons hold on every platform.
struct ServerTree {
    _temp: tempfile::TempDir,
    base: std::path::PathBuf,
    music: std::path::PathBuf,
    cache: std::path::PathBuf,
    own_dirs: crate::library::own_dirs::OwnDirs,
}

fn server_tree() -> ServerTree {
    let temp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(temp.path()).unwrap();
    let music = base.join("music");
    let cache = base.join("srv/data/transcode-cache");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::create_dir_all(base.join("srv/other")).unwrap();
    std::fs::write(music.join("One.wav"), b"x").unwrap();
    std::fs::write(cache.join("Cached.wav"), b"x").unwrap();
    std::fs::write(base.join("srv/other/Fine.wav"), b"x").unwrap();
    let own_dirs = crate::library::own_dirs::OwnDirs::new([base.join("srv/data"), cache.clone()]);
    ServerTree {
        _temp: temp,
        base,
        music,
        cache,
        own_dirs,
    }
}

fn link(target: &std::path::Path, at: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, at).is_ok()
    }
    #[cfg(windows)]
    {
        if target.is_dir() {
            std::os::windows::fs::symlink_dir(target, at).is_ok()
        } else {
            std::os::windows::fs::symlink_file(target, at).is_ok()
        }
    }
}

fn names(discovery: &super::Discovery) -> Vec<&str> {
    discovery
        .paths
        .iter()
        .map(|(_, name)| name.as_str())
        .collect()
}

/// A library beside the server's folders, following links into a link root
/// that holds them: a link into the cache, to a file in it, or to a parent of
/// it whose walk would reach it, never makes the cache music. The rest of the
/// link root still is.
#[test]
fn a_link_from_outside_the_root_never_reaches_a_server_folder() {
    let tree = server_tree();
    if !(link(&tree.cache, &tree.music.join("Alias"))
        && link(
            &tree.cache.join("Cached.wav"),
            &tree.music.join("Direct.wav"),
        )
        && link(&tree.base.join("srv"), &tree.music.join("Srv")))
    {
        eprintln!("skipped: this system will not let the test make a symbolic link");
        return;
    }
    let link_roots = [tree.base.join("srv")];
    let walk = super::discover_audio(
        &super::Reach {
            root: &tree.music,
            follow_links: true,
            link_roots: &link_roots,
            libraries: &[],
            own_dirs: &tree.own_dirs,
        },
        None,
    )
    .unwrap();
    let found = names(&walk);
    assert!(
        found.iter().all(|name| !name.contains("Cached")),
        "the cache was read as music: {found:?}"
    );
    assert!(found.iter().any(|name| name.contains("Fine")), "{found:?}");
    assert!(found.contains(&"One.wav"), "{found:?}");
    // Alias, Direct.wav, and the data folder reached through Srv.
    assert_eq!(walk.skipped_links, 3);
}

/// A scoped walk leaves a server folder out as a full one does, whether the
/// scope names it or a folder above it.
#[test]
fn a_scope_never_walks_a_server_folder() {
    let tree = server_tree();
    for scope in ["srv/data/transcode-cache", "srv/data", "srv"] {
        let walk = super::discover_audio(
            &super::Reach {
                root: &tree.base,
                follow_links: false,
                link_roots: &[],
                libraries: &[],
                own_dirs: &tree.own_dirs,
            },
            Some(&[scope.to_owned()]),
        )
        .unwrap();
        let found = names(&walk);
        assert!(
            found.iter().all(|name| !name.contains("Cached")),
            "{scope}: the cache was read as music: {found:?}"
        );
    }
}

/// A worker's staged files wait in the managed folder's `.delivery`, which
/// the walk never enters by its name; a link to it, or to one of its files,
/// must not let the walk in either (RFC-033). The managed folder's other
/// files, a member's published uploads, are still music.
#[test]
fn a_link_never_reaches_a_workers_staged_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(temp.path()).unwrap();
    let managed = root.join(crate::services::uploads::MANAGED_DIR);
    let staged = managed.join(crate::services::uploads::DELIVERY_DIR);
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("Staged.wav"), b"x").unwrap();
    std::fs::write(managed.join("Published.wav"), b"x").unwrap();
    if !(link(&staged, &root.join("Alias"))
        && link(&staged.join("Staged.wav"), &root.join("Direct.wav")))
    {
        eprintln!("skipped: this system will not let the test make a symbolic link");
        return;
    }
    let walk = super::discover_audio(
        &super::Reach {
            root: &root,
            follow_links: true,
            link_roots: &[],
            libraries: &[],
            own_dirs: &crate::library::own_dirs::OwnDirs::default(),
        },
        None,
    )
    .unwrap();
    let found = names(&walk);
    assert!(
        found.iter().all(|name| !name.contains("Staged")),
        "a staged file was read as music: {found:?}"
    );
    assert!(
        found.iter().any(|name| name.ends_with("Published.wav")),
        "{found:?}"
    );
    assert_eq!(walk.skipped_links, 2);
}

/// The staging folder may itself be a link, to a folder elsewhere in the
/// root: a link to that folder leads among the staged files all the same.
#[test]
fn a_link_reaches_no_staged_file_through_a_linked_staging_folder() {
    let temp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(temp.path()).unwrap();
    let managed = root.join(crate::services::uploads::MANAGED_DIR);
    let stash = root.join(".stash");
    std::fs::create_dir_all(&managed).unwrap();
    std::fs::create_dir_all(&stash).unwrap();
    std::fs::write(stash.join("Staged.wav"), b"x").unwrap();
    if !(link(
        &stash,
        &managed.join(crate::services::uploads::DELIVERY_DIR),
    ) && link(&stash, &root.join("Alias")))
    {
        eprintln!("skipped: this system will not let the test make a symbolic link");
        return;
    }
    let walk = super::discover_audio(
        &super::Reach {
            root: &root,
            follow_links: true,
            link_roots: &[],
            libraries: &[],
            own_dirs: &crate::library::own_dirs::OwnDirs::default(),
        },
        None,
    )
    .unwrap();
    let found = names(&walk);
    assert!(
        found.iter().all(|name| !name.contains("Staged")),
        "a staged file was read as music: {found:?}"
    );
    assert_eq!(walk.skipped_links, 1);
}
