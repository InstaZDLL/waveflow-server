use super::*;

fn words(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn hello(protocols: &[&str], capabilities: &[&str]) -> WorkerHello {
    WorkerHello {
        protocols: words(protocols),
        software_name: "fixture-worker".into(),
        software_version: "0.1.0".into(),
        capabilities: words(capabilities),
    }
}

#[test]
fn the_protocol_agreed_is_the_workers_first_choice_among_those_spoken() {
    assert_eq!(agreed_protocol(&words(&["9", "1-draft"])), Some("1-draft"));
    assert_eq!(agreed_protocol(&words(&["2", "3"])), None);
}

#[test]
fn capabilities_split_into_recognised_sorted_and_unknown_in_order_each_once() {
    let (recognised, unknown) = split_capabilities(&words(&[
        "library:deliver",
        "account:queue",
        "job:acquire.release",
        "future:thing",
        "library:deliver",
        "account:queue",
    ]));
    assert_eq!(
        recognised,
        words(&["job:acquire.release", "library:deliver"])
    );
    assert_eq!(unknown, words(&["account:queue", "future:thing"]));
}

#[test]
fn a_hello_is_bounded_and_spelled_in_the_vocabulary() {
    assert!(validate_hello(&hello(&["1-draft"], &["catalog:read"])).is_ok());
    // No protocol at all is no hello.
    assert!(validate_hello(&hello(&[], &[])).is_err());
    // Upper case, spaces and anything outside `:._-` are not the vocabulary.
    assert!(validate_hello(&hello(&["1-draft"], &["Catalog:Read"])).is_err());
    assert!(validate_hello(&hello(&["1 draft"], &[])).is_err());
    assert!(validate_hello(&hello(&["1-draft"], &["catalog/read"])).is_err());
    let many: Vec<String> = (0..=CAPABILITIES_MAX).map(|n| format!("x:{n}")).collect();
    let mut too_many = hello(&["1-draft"], &[]);
    too_many.capabilities = many;
    assert!(validate_hello(&too_many).is_err());
    let mut unnamed = hello(&["1-draft"], &[]);
    unnamed.software_name = "  ".into();
    assert!(validate_hello(&unnamed).is_err());
    let mut controlled = hello(&["1-draft"], &[]);
    controlled.software_version = "1.0\u{1b}[31m".into();
    assert!(validate_hello(&controlled).is_err());
}

#[test]
fn a_name_and_a_description_are_bounded_and_printable() {
    assert!(validate_worker_name("acquisition").is_ok());
    assert!(validate_worker_name("   ").is_err());
    assert!(validate_worker_name(&"n".repeat(NAME_MAX_CHARS + 1)).is_err());
    assert!(validate_worker_name("tab\there").is_err());
    assert!(validate_description("").is_ok());
    assert!(validate_description("line one\nline two").is_ok());
    assert!(validate_description("bell\u{7}").is_err());
    assert!(validate_description(&"d".repeat(DESCRIPTION_MAX_CHARS + 1)).is_err());
    assert!(validate_max_jobs(0).is_err());
    assert!(validate_max_jobs(MAX_WORKER_MAX_JOBS + 1).is_err());
    assert!(validate_max_jobs(DEFAULT_WORKER_MAX_JOBS).is_ok());
}
