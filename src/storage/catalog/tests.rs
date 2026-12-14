use super::unicode61::is_indexed;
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
    for needle in ["&", " & ", "+ - ( )", "÷", "\"\"", "♥ …", "– —", "😀"] {
        assert_eq!(fts_prefix_query(needle), None, "{needle:?}");
    }
}

/// The tokenizer's table is older than most emoji, and what it does not know
/// it keeps: "🙂" is a token where "😀" and "♥" are not. A word made of one
/// is asked for, since the index can hold it — dropped, it would widen
/// "Sunrise 🙂" to everything named Sunrise.
#[test]
fn a_sign_the_tokenizer_keeps_is_a_term() {
    assert_eq!(fts_prefix_query("🙂").unwrap(), "\"🙂\"*");
    assert_eq!(
        fts_prefix_query("Sunrise 🙂").unwrap(),
        "\"Sunrise\" AND \"🙂\"*"
    );
    assert_eq!(
        fts_prefix_query("Sunrise 🙂 ♥").unwrap(),
        "\"Sunrise\" AND \"🙂\"*"
    );
    assert_eq!(fts_prefix_query("100 ₽").unwrap(), "\"100\" AND \"₽\"*");
}

/// The other way round: a character Unicode calls alphabetic and the
/// tokenizer does not start a token on. An enclosed letter is a symbol to
/// it, with or without the variation selector that makes it an emoji, and
/// kept, the word would empty the answer as "&" did.
#[test]
fn a_letter_the_tokenizer_drops_is_no_term() {
    for needle in ["Sunrise 🅱", "Sunrise 🅱\u{FE0F}", "Sunrise Ⓐ"] {
        assert_eq!(
            fts_prefix_query(needle).unwrap(),
            "\"Sunrise\"*",
            "{needle:?}"
        );
    }
    // A mark with nothing before it starts no token; after a letter it is
    // part of that letter's word, which is kept whole.
    assert_eq!(fts_prefix_query("\u{0301}"), None);
    assert_eq!(
        fts_prefix_query("Cafe\u{0301}").unwrap(),
        "\"Cafe\u{0301}\"*"
    );
}

/// `is_indexed` against the tokenizer itself, for every scalar value: one
/// document per character in an index built as the catalogue's are, and the
/// ones that made a token read back. The rule is a table measured on one
/// SQLite, and this is what holds it to the SQLite the server is built with:
/// the two must agree on every character, since either mistake costs a
/// search its answer — a word dropped that the index holds, or one asked for
/// that it does not.
#[tokio::test]
async fn the_rule_for_a_token_is_the_tokenizers() {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query(
        "CREATE VIRTUAL TABLE probe USING fts5(body, tokenize = 'unicode61 remove_diacritics 2')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("CREATE VIRTUAL TABLE probe_terms USING fts5vocab(probe, instance)")
        .execute(&pool)
        .await
        .unwrap();
    // Every scalar value: the surrogates are no character.
    sqlx::query(
        "INSERT INTO probe (rowid, body) \
         WITH RECURSIVE code(point) AS ( \
           SELECT 1 UNION ALL SELECT point + 1 FROM code WHERE point < 1114111) \
         SELECT point, char(point) FROM code WHERE point NOT BETWEEN 55296 AND 57343",
    )
    .execute(&pool)
    .await
    .unwrap();
    let held: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT doc FROM probe_terms")
        .fetch_all(&pool)
        .await
        .unwrap();
    let mut token = vec![false; 0x11_0000];
    for point in held {
        token[point as usize] = true;
    }
    assert!(
        token.iter().filter(|held| **held).count() > 1_000_000,
        "the probe read the index back"
    );

    for character in (1..=0x10_FFFF).filter_map(char::from_u32) {
        assert_eq!(
            is_indexed(character),
            token[character as usize],
            "U+{:04X}",
            character as u32
        );
    }

    // The signs of #527 and their like are no token, and the ones the table
    // does not know are.
    for sign in "&+-()/,.!?÷…–—·•♥★©€😀🅱Ⓐ\u{0301}\u{FE0F}\u{200D}".chars() {
        assert!(!is_indexed(sign), "{sign}");
    }
    for kept in "a9éß文あ한🙂🤘🫠₽\u{E000}".chars() {
        assert!(is_indexed(kept), "{kept}");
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
