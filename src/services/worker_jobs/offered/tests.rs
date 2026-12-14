use super::*;

const MINUTE: i64 = 60_000;

#[test]
fn a_worker_is_online_for_five_minutes_after_it_called() {
    let heard = WorkersHeard::default();
    let worker = Uuid::from_u128(1);
    assert!(!heard.heard_since(worker, 0));
    heard.heard(worker, 10 * MINUTE);
    assert!(heard.heard_since(worker, 5 * MINUTE));
    assert!(heard.heard_since(worker, 10 * MINUTE));
    assert!(!heard.heard_since(worker, 10 * MINUTE + 1));
}

/// A sighting too old to say a worker is online is dropped at the next call
/// of any worker, so one deleted since is not kept for as long as the server
/// runs.
#[test]
fn a_worker_not_heard_for_five_minutes_is_forgotten() {
    let heard = WorkersHeard::default();
    let (gone, still, late) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    heard.heard(gone, 0);
    heard.heard(still, 2 * MINUTE);
    assert_eq!(heard.0.lock().unwrap().len(), 2);

    // Exactly five minutes after the first: still inside what counts.
    heard.heard(late, 5 * MINUTE);
    assert_eq!(heard.0.lock().unwrap().len(), 3);

    heard.heard(late, 5 * MINUTE + 1);
    let kept = heard.0.lock().unwrap();
    assert!(!kept.contains_key(&gone));
    assert!(kept.contains_key(&still));
    assert_eq!(kept.get(&late), Some(&(5 * MINUTE + 1)));
}
