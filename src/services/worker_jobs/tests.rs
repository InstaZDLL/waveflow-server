use super::*;

/// The SQL the claim and the offer read names the kinds that end in files as
/// a literal, since sqlx takes nothing else: it is the list the code reads.
#[test]
fn the_sql_names_the_delivering_kinds() {
    let listed: Vec<String> = DELIVERING_JOB_KINDS
        .iter()
        .map(|kind| format!("'{kind}'"))
        .collect();
    assert_eq!(delivering_kinds_sql!(), format!("({})", listed.join(", ")));
}

/// A kind delivers exactly when it has a ceiling to deliver under, and every
/// kind offered is known one way or the other.
#[test]
fn a_kind_delivers_exactly_when_it_has_a_ceiling() {
    for kind in OFFERED_JOB_KINDS {
        assert_eq!(
            DELIVERING_JOB_KINDS.contains(kind),
            delivery::delivery_ceiling(kind).is_some(),
            "{kind}"
        );
    }
    for kind in DELIVERING_JOB_KINDS {
        assert!(delivery::delivery_ceiling(kind).is_some(), "{kind}");
    }
    assert_eq!(delivery::delivery_ceiling("enrich.metadata"), None);
}

/// RFC-033 decision 5 says of every `acquire.*` kind that it ends in a
/// delivery: one offered without being listed as such would be handed to a
/// worker that cannot deliver.
#[test]
fn every_acquire_kind_offered_delivers() {
    for kind in OFFERED_JOB_KINDS {
        if kind.starts_with("acquire.") {
            assert!(DELIVERING_JOB_KINDS.contains(kind), "{kind}");
        }
    }
}
