use super::{fts_prefix_query, MAX_SEARCH_QUERY_CHARS, MAX_SEARCH_TERMS};

/// A search query is narrowed to its first terms and characters rather
/// than handed to FTS5 whole (RFC-023 decision 5), and what is kept is
/// still the ordinary expression: the last term kept is the prefix.
#[test]
fn a_search_query_is_bounded_in_terms_and_characters() {
    let words: Vec<String> = (0..40).map(|index| format!("w{index}")).collect();
    let expression = fts_prefix_query(&words.join(" ")).unwrap();
    assert_eq!(expression.matches(" AND ").count(), MAX_SEARCH_TERMS - 1);
    assert!(expression.ends_with(&format!("\"w{}\"*", MAX_SEARCH_TERMS - 1)));

    // One enormous term is cut on a character boundary, accents included.
    let long = "é".repeat(MAX_SEARCH_QUERY_CHARS * 4);
    let expression = fts_prefix_query(&long).unwrap();
    assert_eq!(
        expression.chars().count(),
        MAX_SEARCH_QUERY_CHARS + 3,
        "two quotes and the prefix star around the kept characters"
    );

    // An ordinary search is untouched.
    assert_eq!(
        fts_prefix_query("dark side of the m").unwrap(),
        "\"dark\" AND \"side\" AND \"of\" AND \"the\" AND \"m\"*"
    );
}

/// A word made of signs alone is in no row of the index, and asked for, it
/// answers for the whole needle (#527). It is left out, and what is left is
/// the ordinary expression.
#[test]
fn a_word_the_index_holds_no_token_of_is_left_out_of_the_expression() {
    assert_eq!(
        fts_prefix_query("Simon & Garfunkel").unwrap(),
        "\"Simon\" AND \"Garfunkel\"*"
    );
    assert_eq!(
        fts_prefix_query("Florence + the Machine").unwrap(),
        "\"Florence\" AND \"the\" AND \"Machine\"*"
    );
    assert_eq!(
        fts_prefix_query("Sigur Rós ( )").unwrap(),
        "\"Sigur\" AND \"Rós\"*"
    );

    // A word that holds a letter or a digit among its signs is a token and
    // stays whole: the quoting already keeps its signs from being syntax.
    assert_eq!(
        fts_prefix_query("AC/DC P!nk +44").unwrap(),
        "\"AC/DC\" AND \"P!nk\" AND \"+44\"*"
    );
    assert_eq!(
        fts_prefix_query("ビョーク 포스트").unwrap(),
        "\"ビョーク\" AND \"포스트\"*"
    );
}

/// Search-as-you-type sends "Simon &" on the way to "Simon & Garfunkel". The
/// prefix belongs to the last word kept, not to the last word typed.
#[test]
fn a_trailing_sign_leaves_the_prefix_on_the_word_before_it() {
    assert_eq!(fts_prefix_query("Simon &").unwrap(), "\"Simon\"*");
    assert_eq!(
        fts_prefix_query("Earth, Wind & ").unwrap(),
        "\"Earth,\" AND \"Wind\"*"
    );
}

/// Nothing to search for is the `None` a blank needle already is: `MATCH ''`
/// is an error, and so is an expression made of nothing.
#[test]
fn a_needle_of_signs_alone_names_no_term() {
    for needle in ["&", " & ", "+ - ( )", "÷", "\"\"", "🙂 …"] {
        assert_eq!(fts_prefix_query(needle), None, "{needle:?}");
    }
}

/// The cut comes first and the drop second. Cut after, a long needle would
/// keep the opening sign of the word the cut fell in as its last term, and
/// that sign would be the prefix asked of the index.
#[test]
fn a_sign_left_by_the_cut_is_dropped_and_signs_are_not_counted_as_terms() {
    let kept = "a".repeat(MAX_SEARCH_QUERY_CHARS - 2);
    assert_eq!(
        fts_prefix_query(&format!("{kept} (Deluxe Edition)")).unwrap(),
        format!("\"{kept}\"*"),
        "the cut leaves \"(\" as the last word, which holds no token"
    );

    // Sixteen terms are sixteen words the index can hold: a sign between
    // them takes none of the places.
    let words: Vec<String> = (0..MAX_SEARCH_TERMS)
        .map(|index| format!("w{index}"))
        .collect();
    let expression = fts_prefix_query(&words.join(" & ")).unwrap();
    assert_eq!(expression.matches(" AND ").count(), MAX_SEARCH_TERMS - 1);
    assert!(expression.ends_with(&format!("\"w{}\"*", MAX_SEARCH_TERMS - 1)));
}
