use super::*;

const ACCESS: i64 = 900_000;
const REFRESH: i64 = 30 * 86_400_000;
const NOW: i64 = 1_800_000_000_000;

#[test]
fn a_session_without_an_inherited_deadline_keeps_its_own_lifetimes() {
    assert_eq!(
        session_deadlines(NOW, None, ACCESS, REFRESH),
        Some((NOW + ACCESS, NOW + REFRESH))
    );
}

#[test]
fn an_inherited_deadline_caps_both_lifetimes() {
    // Far enough off to leave the access token whole.
    let deadline = NOW + 3_600_000;
    assert_eq!(
        session_deadlines(NOW, Some(deadline), ACCESS, REFRESH),
        Some((NOW + ACCESS, deadline))
    );
    // Closer than the access lifetime: both end at it, the access token a
    // millisecond first, as the session table requires.
    let deadline = NOW + 60_000;
    assert_eq!(
        session_deadlines(NOW, Some(deadline), ACCESS, REFRESH),
        Some((deadline - 1, deadline))
    );
}

/// At or a millisecond short of the deadline, the cap leaves the access token
/// no time: issuing it would answer a token every request refuses, and on a
/// refresh spend the one presented.
#[test]
fn a_deadline_that_leaves_no_access_time_issues_nothing() {
    assert_eq!(
        session_deadlines(NOW, Some(NOW + 2), ACCESS, REFRESH),
        Some((NOW + 1, NOW + 2))
    );
    for deadline in [NOW + 1, NOW, NOW - 1] {
        assert_eq!(
            session_deadlines(NOW, Some(deadline), ACCESS, REFRESH),
            None,
            "deadline {}",
            deadline - NOW
        );
    }
}
