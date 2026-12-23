use super::*;

/// 2026-10-25T10:00:00Z.
const NOW: i64 = 1_792_922_400_000;

#[test]
fn a_period_starts_at_the_listener_s_midnight() {
    let week = period_start(StatsPeriod::Week, NOW, 0).unwrap();
    assert_eq!(local_date(week, 0).to_string(), "2026-10-19");
    assert_eq!(week % DAY_MS, 0);
    // Two hours ahead of UTC, the day began two hours earlier.
    let east = period_start(StatsPeriod::Week, NOW, 2 * 3_600_000).unwrap();
    assert_eq!(week - east, 2 * 3_600_000);
    let year = period_start(StatsPeriod::Year, NOW, 0).unwrap();
    assert_eq!(local_date(year, 0).to_string(), "2025-11-01");
    assert_eq!(period_start(StatsPeriod::All, NOW, 0), None);
}

#[test]
fn days_are_named_and_folded_into_months() {
    // 2026-10-30, 2026-10-31 and 2026-11-01, as day numbers.
    let first = Date::constant(2026, 10, 30)
        .duration_since(Date::constant(1970, 1, 1))
        .as_hours()
        / 24;
    let days = [(first, 1, 10), (first + 1, 2, 20), (first + 2, 4, 40)];
    let daily = buckets_of(StatsBucketSize::Day, &days);
    assert_eq!(
        daily.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(),
        ["2026-10-30", "2026-10-31", "2026-11-01"]
    );
    let monthly = buckets_of(StatsBucketSize::Month, &days);
    assert_eq!(monthly.len(), 2);
    assert_eq!(monthly[0].label, "2026-10");
    assert_eq!((monthly[0].plays, monthly[0].listening_ms), (3, 30));
    assert_eq!((monthly[1].plays, monthly[1].listening_ms), (4, 40));
}

#[test]
fn a_bounded_timeline_has_every_bucket() {
    let filled = fill_timeline(
        StatsPeriod::Week,
        NOW,
        0,
        vec![StatsBucket {
            label: "2026-10-21".into(),
            plays: 3,
            listening_ms: 600_000,
        }],
    );
    assert_eq!(filled.len(), 7);
    assert_eq!(filled[0].label, "2026-10-19");
    assert_eq!(filled[6].label, "2026-10-25");
    assert_eq!(filled[2].plays, 3);
    assert_eq!(
        fill_timeline(StatsPeriod::Year, NOW, 0, Vec::new()).len(),
        12
    );
}

#[test]
fn a_query_outside_its_bounds_is_refused() {
    assert!(StatsQuery::new(Some("90d"), None, None).is_err());
    assert!(StatsQuery::new(None, Some(15 * 60), None).is_err());
    assert!(StatsQuery::new(None, None, Some(0)).is_err());
    assert!(StatsQuery::new(None, None, Some(51)).is_err());
    let default = StatsQuery::new(None, None, None).unwrap();
    assert_eq!(default.period, StatsPeriod::Month);
    assert_eq!(default.limit, 10);
}

/// The calendar at its edges, held since the library that counts it changed
/// (#543): a year back from January, a month's end, a leap day.
#[test]
fn a_period_is_counted_on_the_calendar() {
    let at = |year, month, day| local_midnight(Date::constant(year, month, day), 0) + 36_000_000;
    let begins = |period, now| local_date(period_start(period, now, 0).unwrap(), 0).to_string();
    // Eleven months before the first of the month, across the year.
    assert_eq!(begins(StatsPeriod::Year, at(2026, 1, 31)), "2025-02-01");
    assert_eq!(begins(StatsPeriod::Year, at(2024, 12, 1)), "2024-01-01");
    // Days are days: back over a February that has twenty-nine of them.
    assert_eq!(begins(StatsPeriod::Week, at(2024, 3, 3)), "2024-02-26");
    assert_eq!(begins(StatsPeriod::Month, at(2024, 3, 29)), "2024-02-29");
    assert_eq!(begins(StatsPeriod::Month, at(2023, 3, 29)), "2023-02-28");

    let year = fill_timeline(StatsPeriod::Year, at(2026, 1, 31), 0, Vec::new());
    let labels: Vec<&str> = year.iter().map(|bucket| bucket.label.as_str()).collect();
    assert_eq!(labels.len(), 12);
    assert_eq!(
        (labels[0], labels[10], labels[11]),
        ("2025-02", "2025-12", "2026-01")
    );
    let week = fill_timeline(StatsPeriod::Week, at(2024, 3, 3), 0, Vec::new());
    let labels: Vec<&str> = week.iter().map(|bucket| bucket.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "2024-02-26",
            "2024-02-27",
            "2024-02-28",
            "2024-02-29",
            "2024-03-01",
            "2024-03-02",
            "2024-03-03"
        ]
    );

    // A listener east or west of UTC has their own date at the same instant.
    let late = at(2024, 2, 29) + 12 * 3_600_000; // 22:00 UTC
    assert_eq!(local_date(late, 3 * 3_600_000).to_string(), "2024-03-01");
    assert_eq!(local_date(late, -3 * 3_600_000).to_string(), "2024-02-29");
    // An instant no calendar holds reads as the epoch's date and fails nothing.
    assert_eq!(local_date(i64::MAX, 1).to_string(), "1970-01-01");
}
