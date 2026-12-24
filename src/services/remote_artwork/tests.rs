use super::*;

#[test]
fn an_account_spends_its_hourly_budget_and_gets_it_back_an_hour_later() {
    let budget = FetchBudget::default();
    let (one, other) = (Uuid::new_v4(), Uuid::new_v4());
    for _ in 0..STATION_IMAGE_FETCHES_PER_HOUR {
        assert!(budget.take(one, 1_000));
    }
    assert!(!budget.take(one, 1_000 + BUDGET_WINDOW_MS - 1));
    // Another account's budget is its own.
    assert!(budget.take(other, 1_000));
    assert!(budget.take(one, 1_000 + BUDGET_WINDOW_MS));
}

/// The window slides: a budget spent at the end of one minute is not whole
/// again at the start of the next, as a window emptied whole would make it.
#[test]
fn no_stretch_of_a_window_holds_more_than_the_budget() {
    let budget = FetchBudget::per_minute(2);
    let account = Uuid::new_v4();
    assert!(budget.take(account, 0));
    assert!(budget.take(account, 59_000));
    assert!(!budget.take(account, 59_500));
    // The first has aged out; the second has not.
    assert!(budget.take(account, 61_000));
    assert!(!budget.take(account, 61_500));
}

#[test]
fn a_request_given_back_is_not_counted() {
    let budget = FetchBudget::per_minute(1);
    let account = Uuid::new_v4();
    assert!(budget.take(account, 0));
    assert!(!budget.take(account, 1));
    budget.give_back(account, 0);
    assert!(budget.take(account, 2));
}

#[test]
fn the_request_given_back_is_the_one_named_not_the_last_one_taken() {
    let budget = FetchBudget::per_minute(2);
    let account = Uuid::new_v4();
    // Two overlap; the older is refused further on, the newer went out.
    assert!(budget.take(account, 0));
    assert!(budget.take(account, 30_000));
    budget.give_back(account, 0);
    assert!(budget.take(account, 40_000));
    // The one that went out is still counted from its own moment: at 61 s
    // it has not aged out, as it would have had the newer been taken away.
    assert!(!budget.take(account, 61_000));
}

#[test]
fn a_request_whose_window_is_over_is_given_back_as_nothing() {
    let budget = FetchBudget::per_minute(1);
    let account = Uuid::new_v4();
    assert!(budget.take(account, 0));
    // The first has aged out, and this one takes its place.
    assert!(budget.take(account, 61_000));
    budget.give_back(account, 0);
    assert!(!budget.take(account, 61_500));
}
