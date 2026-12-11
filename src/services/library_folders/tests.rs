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

#[test]
fn a_colliding_name_takes_the_next_free_suffix() {
    use std::collections::{HashMap, HashSet};
    let mut tree = disk::Tree {
        parent_of: HashMap::new(),
        keys_under: HashMap::new(),
        next_suffix: HashMap::new(),
    };
    // One made by the scan's tree, one by hand with a suffix of its own.
    tree.add("a", None, "twice".into());
    tree.add("b", None, "twice (3)".into());
    let take = |tree: &mut disk::Tree, base: &str| {
        let (name, key) = tree.free_name(&None, base);
        tree.add(&key.clone(), None, key);
        name
    };
    assert_eq!(take(&mut tree, "Twice"), "Twice (2)");
    assert_eq!(take(&mut tree, "TWICE"), "TWICE (4)");
    assert_eq!(take(&mut tree, "twice"), "twice (5)");

    // 5,000 siblings sharing their first 120 characters: every name distinct
    // and a folder name, found in one pass rather than one per sibling.
    let base = "a".repeat(120);
    let started = std::time::Instant::now();
    let names: HashSet<String> = (0..5_000).map(|_| take(&mut tree, &base)).collect();
    assert_eq!(names.len(), 5_000);
    assert!(names.iter().all(|name| folder_name(name).is_some()));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));

    // 2,500 distinct names that differ only past what a suffix cuts, each
    // already taken by a sibling made by hand: their suffixed candidates
    // are the same, and one search covers them all.
    let head = "b".repeat(116);
    for n in 0..2_500 {
        let name = format!("{head}{n:04}");
        tree.add(&format!("hand-{n}"), None, name.to_lowercase());
    }
    let started = std::time::Instant::now();
    let names: HashSet<String> = (0..2_500)
        .map(|n| take(&mut tree, &format!("{head}{n:04}")))
        .collect();
    assert_eq!(names.len(), 2_500);
    assert!(names.iter().all(|name| folder_name(name).is_some()));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    // Names whose suffixed candidates differ share no progress: each gets
    // the lowest number free for it, whatever another reached.
    for tail in ["x", "y"] {
        let name = format!("{}{tail}", "c".repeat(112));
        tree.add(&format!("hand-{tail}"), None, name.to_lowercase());
        assert_eq!(take(&mut tree, &name), format!("{name} (2)"));
    }
    // A long name no sibling holds keeps its own, unsuffixed.
    let alone = format!("{head}alone");
    assert_eq!(take(&mut tree, &alone), alone);
}
