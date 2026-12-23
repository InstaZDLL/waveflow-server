use super::*;

/// The shape of a date on the wire is part of what clients were validated
/// against: a numeric offset, never `Z`, and the milliseconds as three digits
/// or not at all. Held here since the library that prints it changed (#543).
#[test]
fn a_date_is_printed_as_clients_have_always_read_it() {
    for (millis, printed) in [
        (0, "1970-01-01T00:00:00+00:00"),
        (1_704_067_200_000, "2024-01-01T00:00:00+00:00"),
        (1_704_067_200_120, "2024-01-01T00:00:00.120+00:00"),
        (1_704_067_200_007, "2024-01-01T00:00:00.007+00:00"),
        (1_709_251_199_999, "2024-02-29T23:59:59.999+00:00"),
        // Before the epoch, the fraction still counts forward.
        (-1, "1969-12-31T23:59:59.999+00:00"),
        (-1_000, "1969-12-31T23:59:59+00:00"),
        // Past what a calendar holds, the epoch, as an instant nobody can
        // name always was.
        (i64::MAX, "1970-01-01T00:00:00+00:00"),
        (i64::MIN, "1970-01-01T00:00:00+00:00"),
    ] {
        assert_eq!(iso_time(millis), printed, "{millis}");
    }
}

#[test]
fn a_time_is_read_as_milliseconds_or_as_rfc_3339() {
    for (sent, read) in [
        ("1704067200000", 1_704_067_200_000),
        ("-5", -5),
        ("2024-01-01T00:00:00Z", 1_704_067_200_000),
        ("2024-01-01T00:00:00+00:00", 1_704_067_200_000),
        ("2024-01-01T02:00:00.250+02:00", 1_704_067_200_250),
        ("2024-01-01t00:00:00z", 1_704_067_200_000),
        ("2024-01-01 00:00:00Z", 1_704_067_200_000),
        ("1969-12-31T23:59:59.999Z", -1),
    ] {
        assert_eq!(parse_time(sent).ok(), Some(read), "{sent}");
    }
    // An instant needs its offset, and a date that does not exist is none.
    // Neither is one finer than a nanosecond, or past the last the calendar
    // holds, which both read as dates before (#543).
    for sent in [
        "2024-01-01T00:00:00",
        "2024-01-01",
        "2024-02-30T00:00:00Z",
        "2024-01-01T00:00:00.1234567890Z",
        "9999-12-31T00:00:00Z",
        "",
        "soon",
    ] {
        assert!(parse_time(sent).is_err(), "{sent}");
    }
}
