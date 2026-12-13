//! What a client reads before it offers "Request" (RFC-033 decision 9):
//! `GET /api/v2/capabilities`, the kinds each of the caller's libraries
//! takes requests of and a worker could fetch, and whether such a worker is
//! online. Over the fixture of `worker_jobs`.

use super::worker_jobs::*;
use super::*;

/// What `token`'s holder may ask for, library by library.
async fn offered(fx: &Jobs, token: &str) -> serde_json::Value {
    send_json(&fx.router, "GET", "/api/v2/capabilities", token, None)
        .await
        .assert_status(StatusCode::OK)
        .await["libraries"]
        .clone()
}

/// The fixture's one library, offering `kinds`.
fn library_offering(fx: &Jobs, kinds: serde_json::Value) -> serde_json::Value {
    serde_json::json!([{ "library_id": fx.library, "job_kinds": kinds }])
}

/// A worker that declared what a release job needs under its current token
/// and has not called since this server started: its row, written as a `hello`
/// before a restart would have left it.
async fn silent_worker(fx: &Jobs, name: &str) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    let now = now_ms();
    sqlx::query(
        "INSERT INTO worker (id, name, name_key, token_hash, capabilities_json, created_at, \
                             updated_at, token_issued_at, last_seen_at, token_greeted) \
         VALUES (?, ?, ?, ?, '[\"job:acquire.release\",\"library:deliver\"]', ?, ?, ?, ?, 1)",
    )
    .bind(id.to_string())
    .bind(name)
    .bind(name)
    .bind(id.as_bytes().repeat(2))
    .bind(now)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    id
}

/// What a release job needs of a worker: to fetch it, and to deliver it.
const FETCHES: [&str; 2] = ["job:acquire.release", "library:deliver"];

/// The fixture as a release can be asked for in it: the library takes files,
/// and its worker declares and is granted both things a release job needs.
async fn offering_fixture() -> Jobs {
    let fx = jobs_fixture().await;
    fx.accept_uploads(true).await;
    hello(&fx.router, &fx.worker_token, &FETCHES).await;
    fx.grant(&fx.owner, &FETCHES)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx
}

#[tokio::test]
async fn a_member_learns_what_a_library_takes_and_who_would_fetch_it() {
    let fx = offering_fixture().await;
    let release = serde_json::json!([{ "kind": "acquire.release", "worker_online": true }]);
    let nothing = serde_json::json!([]);

    // The library takes releases, and its worker has just said hello: a
    // listener is told as much as its owner.
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, release.clone())
    );
    assert_eq!(
        offered(&fx, &fx.owner).await,
        library_offering(&fx, release.clone())
    );

    // Somebody who belongs to no library is told of none, this one
    // included.
    let (_, outsider) = user_token(&fx.state, "jobs-outsider").await;
    assert_eq!(offered(&fx, &outsider).await, nothing);
    // And it is asked with a member's credential, not a worker's.
    send_json(
        &fx.router,
        "GET",
        "/api/v2/capabilities",
        &fx.worker_token,
        None,
    )
    .await
    .assert_status(StatusCode::UNAUTHORIZED)
    .await;

    // A kind the library turned off is not offered: the library is still
    // listed, with nothing to ask for.
    fx.set_policy("off").await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, nothing.clone())
    );
    fx.set_policy("auto").await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, release.clone())
    );

    // Nor is one no worker could take and deliver: the grant withdrawn, or
    // left with one of the two things a release job needs.
    for grant in [
        &[][..],
        &["library:deliver"][..],
        &["job:acquire.release"][..],
    ] {
        fx.grant(&fx.owner, grant)
            .await
            .assert_status(StatusCode::OK)
            .await;
        assert_eq!(
            offered(&fx, &fx.listener).await,
            library_offering(&fx, nothing.clone()),
            "granted {grant:?}"
        );
    }
    fx.grant(&fx.owner, &FETCHES)
        .await
        .assert_status(StatusCode::OK)
        .await;

    // Granted both, but the worker says under its token that it does one
    // of them, or neither.
    for declared in [
        &[][..],
        &["library:deliver"][..],
        &["job:acquire.release"][..],
    ] {
        hello(&fx.router, &fx.worker_token, declared).await;
        assert_eq!(
            offered(&fx, &fx.listener).await,
            library_offering(&fx, nothing.clone()),
            "declared {declared:?}"
        );
    }
    hello(&fx.router, &fx.worker_token, &FETCHES).await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, release.clone())
    );

    // A library that takes no file would refuse the delivery.
    fx.accept_uploads(false).await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, nothing.clone())
    );
    fx.accept_uploads(true).await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, release.clone())
    );

    // Its token replaced: what the old one declared is history, and
    // nothing is in force until the new one has said hello.
    let rotated = send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/admin/workers/{}/token", fx.worker),
        &fx.admin_session,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, nothing.clone())
    );
    hello(&fx.router, rotated["secret"].as_str().unwrap(), &FETCHES).await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, release.clone())
    );

    // Disabled, the worker can take nothing.
    send_json(
        &fx.router,
        "PATCH",
        &format!("/api/v2/admin/workers/{}", fx.worker),
        &fx.admin_session,
        Some(serde_json::json!({"disabled": true})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(&fx, nothing)
    );
}

#[tokio::test]
async fn a_worker_not_heard_since_the_server_started_reads_as_offline() {
    let fx = offering_fixture().await;
    // The fixture's worker gives way to one that has not called this
    // process: the kind is still offered, and nobody is online to take it.
    fx.grant(&fx.owner, &[])
        .await
        .assert_status(StatusCode::OK)
        .await;
    let silent = silent_worker(&fx, "silent").await;
    send_json(
        &fx.router,
        "PUT",
        &format!("/api/v2/libraries/{}/workers/{silent}", fx.library),
        &fx.owner,
        Some(serde_json::json!({"capabilities": FETCHES})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(
            &fx,
            serde_json::json!([{ "kind": "acquire.release", "worker_online": false }])
        )
    );

    // One worker heard is enough, whatever the other does.
    fx.grant(&fx.owner, &FETCHES)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(
        offered(&fx, &fx.listener).await,
        library_offering(
            &fx,
            serde_json::json!([{ "kind": "acquire.release", "worker_online": true }])
        )
    );
}

#[tokio::test]
async fn nothing_is_offered_while_the_worker_contract_is_off() {
    let fx = offering_fixture().await;
    // The same server, its registry, grants and policies as they are, served
    // with `WAVEFLOW_WORKERS` off: no worker can take anything.
    let mut config = waveflow_server::Config::for_data_dir(fx._dir.path().join("data"));
    config.workers.enabled = false;
    let off = waveflow_server::app(&config, fx.state.clone());
    let offered = send_json(&off, "GET", "/api/v2/capabilities", &fx.listener, None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(
        offered["libraries"],
        library_offering(&fx, serde_json::json!([]))
    );
}
