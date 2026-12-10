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

/// An account inserted as a row: these tests issue sessions without a
/// password, as a redeemed code does.
async fn account(state: &crate::AppState, username: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'not a hash', 'user', 0, 0, 0)",
    )
    .bind(id.to_string())
    .bind(username)
    .execute(state.db.pool())
    .await
    .unwrap();
    id
}

/// Waits until a request spawned while the test holds the writer gate is
/// queued on it: `writer_guard` clones the gate's `Arc` before it awaits.
async fn queued_on_the_gate(state: &crate::AppState, before: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while state.db.writer_handles() == before {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the request reaches the writer gate");
}

/// An access lifetime of one second and a refresh that waits longer than
/// that for the writer gate. Its deadlines are counted from after the wait:
/// counted from before it, the rotation spent the refresh token presented and
/// then refused to hand back its successor, which signed the client out with
/// a refresh token weeks from its end.
#[tokio::test]
async fn a_refresh_that_waits_for_the_gate_counts_its_lifetime_from_after_the_wait() {
    let temp = tempfile::tempdir().unwrap();
    let mut config = crate::Config::for_data_dir(temp.path().join("data"));
    config.access_token_ttl = std::time::Duration::from_secs(1);
    let state = crate::initialize(&config).await.unwrap();
    let user = account(&state, "slow-refresh").await;
    let issued = state
        .auth
        .issue_session_for_account(user, "phone", &[], SessionOrigin::Password, None, None)
        .await
        .unwrap();

    let auth = state.auth.clone();
    let presented = issued.refresh_token.clone();
    let gate = state.db.writer_guard().await;
    let before = state.db.writer_handles();
    let refresh = tokio::spawn(async move { auth.refresh(&presented).await });
    queued_on_the_gate(&state, before).await;
    tokio::time::sleep(std::time::Duration::from_millis(1_200)).await;
    drop(gate);

    let refreshed = refresh.await.unwrap().expect("the rotation is answered");
    state
        .auth
        .authenticate(&refreshed.access_token)
        .await
        .expect("an access token alive when it is handed back");
}

/// A session refused because the API token it descends from was revoked
/// leaves no device behind: the two are written together or not at all.
#[tokio::test]
async fn a_session_its_lineage_refuses_records_no_device() {
    let temp = tempfile::tempdir().unwrap();
    let config = crate::Config::for_data_dir(temp.path().join("data"));
    let state = crate::initialize(&config).await.unwrap();
    let user = account(&state, "revoked-pairing").await;
    let token = state
        .db
        .create_api_token(
            crate::storage::database::NewApiToken {
                actor_id: user,
                user_id: user,
                name: "Agent",
                token_hash: &security::token_hash("wfapi_unit"),
                scopes: &[],
                expires_at: None,
                authorizing_token_id: None,
            },
            now_ms(),
        )
        .await
        .unwrap()
        .expect("no lineage to refuse it");
    sqlx::query("UPDATE api_token SET revoked_at = ? WHERE id = ?")
        .bind(now_ms())
        .bind(token.id.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();

    let refused = state
        .auth
        .issue_session_for_account(
            user,
            "phone",
            &[],
            SessionOrigin::Delegated,
            None,
            Some(token.id),
        )
        .await;
    assert!(matches!(refused, Err(AuthError::InvalidCredentials)));
    let devices: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM device WHERE user_id = ?")
        .bind(user.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(devices, 0);
}
