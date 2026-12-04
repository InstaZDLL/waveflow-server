use super::*;

/// A data directory with the artwork inside it and a cache beside it, as real
/// folders: the paths are canonical on every platform the suite runs on.
struct Layout {
    _temp: tempfile::TempDir,
    base: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    dirs: OwnDirs,
}

fn layout() -> Layout {
    let temp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(temp.path()).unwrap();
    let data = base.join("data");
    let cache = base.join("cache");
    std::fs::create_dir_all(data.join("artwork")).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    let dirs = OwnDirs::new([data.clone(), data.join("artwork"), cache.clone()]);
    Layout {
        _temp: temp,
        base,
        data,
        cache,
        dirs,
    }
}

#[test]
fn a_root_that_holds_a_server_folder_is_named() {
    let layout = layout();
    let file_system_root = layout.base.ancestors().last().unwrap();
    assert!(layout.dirs.held_by(file_system_root).is_some());
    assert!(layout.dirs.held_by(&layout.base).is_some());
    assert_eq!(
        layout.dirs.held_by(&layout.cache),
        Some(layout.cache.as_path())
    );
}

#[test]
fn a_root_beside_or_inside_them_is_not() {
    let layout = layout();
    assert_eq!(layout.dirs.held_by(&layout.base.join("music")), None);
    // Inside the data directory: the server writes nothing under it.
    assert_eq!(layout.dirs.held_by(&layout.data.join("music")), None);
    // A shared prefix of characters is not a shared folder.
    assert_eq!(layout.dirs.held_by(&layout.base.join("dat")), None);
}

#[test]
fn a_server_folder_is_kept_out_unless_it_holds_the_library() {
    let layout = layout();
    let root = &layout.base;
    assert!(layout
        .dirs
        .keeps_out(root, &layout.data.join("waveflow.db-wal")));
    assert!(layout
        .dirs
        .keeps_out(root, &layout.cache.join("ab/cd.flac")));
    assert!(!layout
        .dirs
        .keeps_out(root, &layout.base.join("music/album/01.flac")));
    // A library kept inside the data directory still hears its own music.
    let inside = layout.data.join("music");
    assert!(!layout.dirs.keeps_out(&inside, &inside.join("01.flac")));
    // From a library beside them, through a link that leaves the root: the
    // cache is still the server's.
    let beside = layout.base.join("music");
    assert!(layout
        .dirs
        .keeps_out(&beside, &layout.cache.join("ab/cd.flac")));
    // From a library inside the data directory, a sibling server folder
    // is kept out all the same.
    assert!(layout
        .dirs
        .keeps_out(&inside, &layout.data.join("artwork/x.jpg")));
}

#[test]
fn a_server_folder_is_known_by_its_exact_path() {
    let layout = layout();
    assert!(layout.dirs.is_own(&layout.data));
    assert!(!layout.dirs.is_own(&layout.base));
    assert!(!layout.dirs.is_own(&layout.data.join("music")));
}

#[test]
fn a_folder_not_made_yet_still_counts() {
    let layout = layout();
    let later = layout.base.join("canvas-to-come");
    let dirs = OwnDirs::new([later.clone()]);
    assert_eq!(dirs.held_by(&layout.base), Some(later.as_path()));
}

/// A data directory reached through a link: a cache not made yet is named by
/// the link's target, as the root of a library made there later will be.
#[test]
fn a_folder_not_made_yet_is_named_by_its_resolved_parent() {
    let temp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(temp.path()).unwrap();
    let real = base.join("disk-data");
    std::fs::create_dir_all(&real).unwrap();
    let linked = base.join("srv-data");
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&real, &linked).is_ok();
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_dir(&real, &linked).is_ok();
    if !made {
        eprintln!("skipped: this system will not let the test make a symbolic link");
        return;
    }
    let dirs = OwnDirs::new([linked.join("transcode-cache")]);
    let cache = real.join("transcode-cache");
    std::fs::create_dir_all(&cache).unwrap();
    let root = std::fs::canonicalize(&cache).unwrap();
    assert_eq!(dirs.held_by(&root), Some(root.as_path()));
}

/// An empty data directory is the working directory, and so is the parent of
/// a database named by a bare file name: neither may drop out of the list.
#[test]
fn an_empty_folder_is_the_working_directory() {
    let here = std::fs::canonicalize(".").unwrap();
    let bare_parent = Path::new("waveflow.db").parent().unwrap().to_path_buf();
    for dir in [PathBuf::new(), bare_parent] {
        let dirs = OwnDirs::new([dir]);
        assert_eq!(dirs.held_by(&here), Some(here.as_path()));
    }
}
