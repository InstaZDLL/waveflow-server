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
fn only_a_write_in_a_server_folder_under_the_root_is_shadowed() {
    let layout = layout();
    let root = &layout.base;
    assert!(layout
        .dirs
        .shadows(root, &layout.data.join("waveflow.db-wal")));
    assert!(layout.dirs.shadows(root, &layout.cache.join("ab/cd.flac")));
    assert!(!layout
        .dirs
        .shadows(root, &layout.base.join("music/album/01.flac")));
    // A library kept inside the data directory still hears its own music.
    let inside = layout.data.join("music");
    assert!(!layout.dirs.shadows(&inside, &inside.join("01.flac")));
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
