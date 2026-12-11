use super::*;

#[test]
fn a_folder_name_is_trimmed_bounded_and_folded() {
    assert_eq!(
        folder_name("  Été / 2024 "),
        Some(("Été / 2024".into(), "été / 2024".into()))
    );
    assert_eq!(
        folder_name(&"é".repeat(120)).map(|(name, _)| name.chars().count()),
        Some(120)
    );
    for refused in ["", "   ", "tab\there", "line\nbreak"] {
        assert!(folder_name(refused).is_none(), "{refused:?}");
    }
    assert!(folder_name(&"é".repeat(121)).is_none());
}

#[test]
fn a_track_mirrors_the_folder_it_sits_in_on_disk() {
    use disk::{disk_folder, DiskFolder};
    let components = |path| match disk_folder(path) {
        DiskFolder::In(components) => components,
        DiskFolder::AtRoot => vec!["<root>".to_owned()],
        DiskFolder::Excluded => vec!["<excluded>".to_owned()],
    };
    assert_eq!(components("Rock/Album/01.flac"), ["Rock", "Album"]);
    assert_eq!(components("01.flac"), ["<root>"]);
    assert_eq!(components(".waveflow-managed/abc.flac"), ["<excluded>"]);
    assert_eq!(components("Artist/clips/song.flac"), ["<excluded>"]);
    // Deeper than the cap: cut to it.
    let deep = (1..=20)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("/")
        + "/t.flac";
    assert_eq!(components(&deep).len(), MAX_FOLDER_DEPTH as usize);
}

#[test]
fn a_mirrored_name_fits_a_folder_name_with_its_suffix() {
    use disk::{mirrored_name, numbered};
    assert_eq!(mirrored_name("  Twice "), "Twice");
    assert_eq!(mirrored_name("tab\there"), "tab here");
    assert_eq!(mirrored_name("   "), "_");
    let long = mirrored_name(&"é".repeat(200));
    assert_eq!(long.chars().count(), 120);
    assert_eq!(numbered("Twice", 1), "Twice");
    assert_eq!(numbered("Twice", 2), "Twice (2)");
    let suffixed = numbered(&long, 12);
    assert_eq!(suffixed.chars().count(), 120);
    assert!(suffixed.ends_with(" (12)"));
    assert!(folder_name(&suffixed).is_some());
}
