use super::*;

#[test]
fn a_name_of_words_keeps_the_fold_the_desktop_makes() {
    for name in ["Björk", "  AC/DC ", "Sigur Rós — ( )", "Hip-Hop", "2814"] {
        assert_eq!(
            canonical_key(name),
            waveflow_core::scanner::canonical_name(name),
            "{name}"
        );
    }
}

#[test]
fn a_name_with_no_letter_or_digit_is_keyed_on_itself() {
    assert_eq!(canonical_key("░█░█░░█░█░█░"), "░█░█░░█░█░█░");
    assert_eq!(canonical_key("  ░  ▒ \t▓ █ "), "░ ▒ ▓ █");
    assert_eq!(canonical_key("!?!"), "!?!");
    // Two such names are two names, where the fold alone made them one.
    assert_ne!(canonical_key("░█░█░░█░█░█░"), canonical_key("░ ▒ ▓ █"));
}

#[test]
fn only_a_blank_name_has_no_key() {
    assert_eq!(canonical_key(""), "");
    assert_eq!(canonical_key(" \t\u{3000}"), "");
    // Not whitespace and not alphanumeric: still a name, so still a key.
    assert!(!canonical_key("\u{200b}").is_empty());
}
