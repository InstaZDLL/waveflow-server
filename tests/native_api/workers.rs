//! The registry of external workers and a worker's `hello` (RFC-033, step 1).

use super::*;

/// The router with the worker contract turned on, as `WAVEFLOW_WORKERS=true`
/// would mount it.
fn with_workers(
    config: &waveflow_server::config::Config,
    state: &waveflow_server::AppState,
) -> axum::Router {
    let mut config = config.clone();
    config.workers.enabled = true;
    waveflow_server::app(&config, state.clone())
}

/// An administrator and a session a person opened for it, which is what
/// minting a worker token asks for. Opened directly, without a password, so
/// no test fixture holds a literal one.
async fn admin_session(state: &waveflow_server::AppState, username: &str) -> (uuid::Uuid, String) {
    let (id, _api_token) = admin_with_api_token(state, username).await;
    let session = state
        .auth
        .issue_session_for_account(
            id,
            "Workers test",
            &[],
            waveflow_server::storage::database::SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap();
    (id, session.access_token)
}

/// An ordinary account's API token, the row inserted as SQL so no password is
/// hashed for an account that never signs in.
async fn listener_token(state: &waveflow_server::AppState, admin: uuid::Uuid) -> String {
    let now = now_ms();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, 'worker-listener', 'this-account-never-authenticates', 'user', 0, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await
    .unwrap();
    state
        .services
        .create_api_token(
            admin,
            waveflow_server::services::MintingCredential::OPERATOR,
            "worker-listener",
            "test fixture",
            &[],
        )
        .await
        .unwrap()
        .1
}

async fn register(
    router: &axum::Router,
    admin: &str,
    body: serde_json::Value,
) -> serde_json::Value {
    let response = send_json(router, "POST", "/api/v2/admin/workers", admin, Some(body)).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await
}

fn hello_body(protocols: &[&str], capabilities: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "protocols": protocols,
        "software": {"name": "fixture-worker", "version": "0.1.0"},
        "capabilities": capabilities,
    })
}

async fn hello_status(router: &axum::Router, token: &str) -> StatusCode {
    send_json(
        router,
        "POST",
        "/api/v2/worker/hello",
        token,
        Some(hello_body(&["1-draft"], &[])),
    )
    .await
    .status()
}

async fn audit_kinds(state: &waveflow_server::AppState, worker_id: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT kind FROM audit_event WHERE subject_id = ? ORDER BY id")
        .bind(worker_id)
        .fetch_all(state.db.pool())
        .await
        .unwrap()
}

/// Off, as an upgraded server runs it: the registry is kept, and a registered
/// worker still cannot say `hello`, because the route is not there.
#[tokio::test]
async fn the_worker_routes_are_not_there_until_the_operator_turns_them_on() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_session(&state, "workers-off-admin").await;
    let router = waveflow_server::app(&config, state.clone());

    let registry = send_json(&router, "GET", "/api/v2/admin/workers", &admin_token, None).await;
    assert_eq!(registry.status(), StatusCode::OK);
    let registry = json_body(registry).await;
    assert_eq!(registry["enabled"], false);
    assert_eq!(registry["protocols"], serde_json::json!(["1-draft"]));

    let worker = register(
        &router,
        &admin_token,
        serde_json::json!({"name": "prepared"}),
    )
    .await;
    let secret = worker["secret"].as_str().unwrap();
    assert!(
        secret.starts_with("wfw_"),
        "a worker token carries its prefix"
    );
    assert_eq!(hello_status(&router, secret).await, StatusCode::NOT_FOUND);

    // The same worker, the same token, once the contract is on.
    assert_eq!(
        hello_status(&with_workers(&config, &state), secret).await,
        StatusCode::OK
    );
}

/// A registered worker says `hello`: the server agrees on a protocol, sorts
/// what it declared into recognised and unknown, and the administrator sees
/// what it said and when.
#[tokio::test]
async fn a_registered_worker_says_hello_and_the_registry_records_it() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_session(&state, "workers-hello-admin").await;
    let router = with_workers(&config, &state);

    let worker = register(
        &router,
        &admin_token,
        serde_json::json!({"name": "acquisition", "description": "Finds records", "max_jobs": 2}),
    )
    .await;
    let secret = worker["secret"].as_str().unwrap().to_owned();
    assert_eq!(worker["max_jobs"], 2);
    assert!(worker["last_seen_at"].is_null());

    let answer = send_json(
        &router,
        "POST",
        "/api/v2/worker/hello",
        &secret,
        Some(hello_body(
            &["2", "1-draft"],
            &[
                "library:deliver",
                "account:queue",
                "job:acquire.release",
                "library:deliver",
            ],
        )),
    )
    .await;
    assert_eq!(answer.status(), StatusCode::OK);
    let answer = json_body(answer).await;
    assert_eq!(answer["protocol"], "1-draft");
    assert_eq!(answer["worker_name"], "acquisition");
    assert_eq!(answer["max_jobs"], 2);
    assert_eq!(
        answer["recognised"],
        serde_json::json!(["job:acquire.release", "library:deliver"])
    );
    // The account capabilities belong to an extension this server does not
    // speak yet: unknown, never an error.
    assert_eq!(answer["unknown"], serde_json::json!(["account:queue"]));

    let listing = send_json(&router, "GET", "/api/v2/admin/workers", &admin_token, None).await;
    let text = body_text(listing).await;
    assert!(
        !text.contains(&secret),
        "the registry never shows a token again"
    );
    let listing: serde_json::Value = serde_json::from_str(&text).unwrap();
    let seen = &listing["workers"][0];
    assert_eq!(seen["protocol"], "1-draft");
    assert_eq!(seen["software_name"], "fixture-worker");
    assert_eq!(seen["software_version"], "0.1.0");
    assert_eq!(
        seen["capabilities"],
        serde_json::json!(["job:acquire.release", "library:deliver"])
    );
    assert!(seen["last_seen_at"].as_i64().is_some());
    assert!(omits(seen, "secret"));

    // No protocol in common: nothing it declares means anything here.
    let stranger = send_json(
        &router,
        "POST",
        "/api/v2/worker/hello",
        &secret,
        Some(hello_body(&["9"], &["library:deliver"])),
    )
    .await;
    assert_eq!(stranger.status(), StatusCode::OK);
    let stranger = json_body(stranger).await;
    assert!(stranger["protocol"].is_null());
    assert_eq!(stranger["protocols"], serde_json::json!(["1-draft"]));
    assert_eq!(stranger["recognised"], serde_json::json!([]));
    assert_eq!(stranger["unknown"], serde_json::json!(["library:deliver"]));

    // Outside the vocabulary, or past its bounds, is a malformed hello.
    for body in [
        hello_body(&["1-draft"], &["Library:Deliver"]),
        hello_body(&[], &[]),
        serde_json::json!({"protocols": ["1-draft"], "software": {"name": "", "version": "1"}}),
    ] {
        let refused = send_json(&router, "POST", "/api/v2/worker/hello", &secret, Some(body)).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // The document names the worker's own credential on its route, and no
    // scope refusal it could never meet.
    let document = json_body(
        router
            .clone()
            .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    let hello = &document["paths"]["/api/v2/worker/hello"]["post"];
    assert_eq!(hello["security"], serde_json::json!([{"worker": []}]));
    assert!(hello["responses"]["403"].is_null());
    assert!(document["components"]["securitySchemes"]["worker"].is_object());
}

/// A worker token opens the worker routes and nothing else, and nothing else
/// opens them.
#[tokio::test]
async fn a_worker_token_opens_the_worker_routes_and_nothing_else() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_session(&state, "workers-shape-admin").await;
    let router = with_workers(&config, &state);
    let worker = register(&router, &admin_token, serde_json::json!({"name": "shaped"})).await;
    let secret = worker["secret"].as_str().unwrap();

    for (method, uri) in [
        ("GET", "/api/v2/admin/workers"),
        ("GET", "/api/v2/libraries"),
    ] {
        let refused = send_json(&router, method, uri, secret, None).await;
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    // An administrator's API token is not a worker's.
    assert_eq!(
        hello_status(&router, &admin_token).await,
        StatusCode::UNAUTHORIZED
    );
    // A token of the right shape that names no worker.
    let forged = format!("wfw_{}", "A".repeat(43));
    assert_eq!(
        hello_status(&router, &forged).await,
        StatusCode::UNAUTHORIZED
    );
    // No credential at all.
    let bare = router
        .clone()
        .oneshot(json_request(
            "/api/v2/worker/hello",
            hello_body(&["1-draft"], &[]),
        ))
        .await
        .unwrap();
    assert_eq!(bare.status(), StatusCode::UNAUTHORIZED);
}

/// Disabling, rotating and deleting each stop the token at the next call, and
/// each is in the audit trail.
#[tokio::test]
async fn disabling_rotating_and_deleting_stop_the_token_at_once() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_session(&state, "workers-life-admin").await;
    let router = with_workers(&config, &state);
    let worker = register(
        &router,
        &admin_token,
        serde_json::json!({"name": "lifecycle"}),
    )
    .await;
    let id = worker["id"].as_str().unwrap().to_owned();
    let first = worker["secret"].as_str().unwrap().to_owned();
    let path = format!("/api/v2/admin/workers/{id}");

    let disabled = send_json(
        &router,
        "PATCH",
        &path,
        &admin_token,
        Some(serde_json::json!({"disabled": true})),
    )
    .await;
    assert_eq!(disabled.status(), StatusCode::OK);
    assert_eq!(json_body(disabled).await["disabled"], true);
    assert_eq!(
        hello_status(&router, &first).await,
        StatusCode::UNAUTHORIZED
    );
    let enabled = send_json(
        &router,
        "PATCH",
        &path,
        &admin_token,
        Some(serde_json::json!({"disabled": false})),
    )
    .await;
    assert_eq!(enabled.status(), StatusCode::OK);
    assert_eq!(hello_status(&router, &first).await, StatusCode::OK);

    let rotated = send_json(
        &router,
        "POST",
        &format!("{path}/token"),
        &admin_token,
        None,
    )
    .await;
    assert_eq!(rotated.status(), StatusCode::OK);
    let rotated = json_body(rotated).await;
    let second = rotated["secret"].as_str().unwrap().to_owned();
    assert_ne!(first, second);
    // The old token's last hello stays as history, but is not taken for a
    // hello under the new one — whatever the two clocks read.
    assert!(rotated["last_seen_at"].is_i64());
    assert_eq!(rotated["greeted_with_current_token"], false);
    assert_eq!(
        hello_status(&router, &first).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(hello_status(&router, &second).await, StatusCode::OK);
    let listed = send_json(&router, "GET", "/api/v2/admin/workers", &admin_token, None).await;
    assert_eq!(
        json_body(listed).await["workers"][0]["greeted_with_current_token"],
        true
    );

    let deleted = send_json(&router, "DELETE", &path, &admin_token, None).await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        hello_status(&router, &second).await,
        StatusCode::UNAUTHORIZED
    );
    for (method, uri) in [
        ("DELETE", path.clone()),
        ("PATCH", path.clone()),
        ("POST", format!("{path}/token")),
    ] {
        let body = (method == "PATCH").then(|| serde_json::json!({"disabled": true}));
        let missing = send_json(&router, method, &uri, &admin_token, body).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND, "{method} {uri}");
    }

    assert_eq!(
        audit_kinds(&state, &id).await,
        [
            "worker.registered",
            "worker.disabled",
            "worker.enabled",
            "worker.token_rotated",
            "worker.deleted",
        ]
    );
}

/// A worker token is minted only on a session a person opened: an API token,
/// or a session an API token authorized, would hand on neither its deadline
/// nor its revocation, so they are refused. What mints nothing stays open to
/// them.
#[tokio::test]
async fn only_a_person_mints_a_worker_token() {
    let (_temp, config, state) = test_app().await;
    let (admin, api_token) = admin_with_api_token(&state, "workers-delegated-admin").await;
    let router = with_workers(&config, &state);
    let delegated = state
        .auth
        .issue_session_for_account(
            admin,
            "Paired by a token",
            &[],
            waveflow_server::storage::database::SessionOrigin::Delegated,
            None,
            None,
        )
        .await
        .unwrap()
        .access_token;
    let session = state
        .auth
        .issue_session_for_account(
            admin,
            "Signed in",
            &[],
            waveflow_server::storage::database::SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap()
        .access_token;
    let worker = register(&router, &session, serde_json::json!({"name": "minted"})).await;
    let path = format!("/api/v2/admin/workers/{}", worker["id"].as_str().unwrap());

    for credential in [&api_token, &delegated] {
        let registered = send_json(
            &router,
            "POST",
            "/api/v2/admin/workers",
            credential,
            Some(serde_json::json!({"name": "refused"})),
        )
        .await;
        assert_eq!(registered.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            json_body(registered).await["code"],
            "interactive_session_required"
        );
        let rotated = send_json(&router, "POST", &format!("{path}/token"), credential, None).await;
        assert_eq!(rotated.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            json_body(rotated).await["code"],
            "interactive_session_required"
        );
    }
    // Nothing was minted, and the token issued by the person still works.
    assert_eq!(
        hello_status(&router, worker["secret"].as_str().unwrap()).await,
        StatusCode::OK
    );

    // Reading, disabling and deleting mint nothing, and stay open to a token.
    let listed = send_json(&router, "GET", "/api/v2/admin/workers", &api_token, None).await;
    assert_eq!(listed.status(), StatusCode::OK);
    assert_eq!(
        json_body(listed).await["workers"].as_array().unwrap().len(),
        1
    );
    let disabled = send_json(
        &router,
        "PATCH",
        &path,
        &api_token,
        Some(serde_json::json!({"disabled": true})),
    )
    .await;
    assert_eq!(disabled.status(), StatusCode::OK);
    // Enabling puts the token back in service: a person's act, as minting is.
    let restored = send_json(
        &router,
        "PATCH",
        &path,
        &api_token,
        Some(serde_json::json!({"disabled": false})),
    )
    .await;
    assert_eq!(restored.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        json_body(restored).await["code"],
        "interactive_session_required"
    );
    assert_eq!(
        hello_status(&router, worker["secret"].as_str().unwrap()).await,
        StatusCode::UNAUTHORIZED
    );
    let restored = send_json(
        &router,
        "PATCH",
        &path,
        &session,
        Some(serde_json::json!({"disabled": false})),
    )
    .await;
    assert_eq!(restored.status(), StatusCode::OK);
    assert_eq!(
        hello_status(&router, worker["secret"].as_str().unwrap()).await,
        StatusCode::OK
    );
    let deleted = send_json(&router, "DELETE", &path, &api_token, None).await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
}

/// A session signed out while its request waited for the writer gate mints
/// nothing: the registry asks again, inside its own write, whether the session
/// is live. Driven through the service, where nothing else checks the session,
/// so only that second check can refuse.
#[tokio::test]
async fn a_session_signed_out_before_the_write_mints_nothing() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = admin_session(&state, "workers-late-admin").await;
    let router = with_workers(&config, &state);
    let worker = register(&router, &admin_token, serde_json::json!({"name": "kept"})).await;
    let worker_id: uuid::Uuid = worker["id"].as_str().unwrap().parse().unwrap();
    let session_id: String = sqlx::query_scalar("SELECT id FROM session WHERE user_id = ?")
        .bind(admin.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE session SET revoked_at = ? WHERE id = ?")
        .bind(now_ms())
        .bind(&session_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    let actor = waveflow_server::services::WorkerActor {
        id: admin,
        session_id: Some(session_id.parse().unwrap()),
    };

    let registered = state
        .services
        .register_worker(actor, "late", "", None)
        .await;
    assert!(matches!(
        registered,
        Err(waveflow_server::services::ServiceError::CredentialGone)
    ));
    let rotated = state.services.rotate_worker_token(actor, worker_id).await;
    assert!(matches!(
        rotated,
        Err(waveflow_server::services::ServiceError::CredentialGone)
    ));
    // A write that mints nothing is held to the session too.
    let deleted = state.services.delete_worker(actor, worker_id).await;
    assert!(matches!(
        deleted,
        Err(waveflow_server::services::ServiceError::CredentialGone)
    ));

    // Nothing written: no new worker, and the token in service still works.
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM worker")
        .fetch_all(state.db.pool())
        .await
        .unwrap();
    assert_eq!(names, ["kept"]);
    assert_eq!(
        hello_status(&router, worker["secret"].as_str().unwrap()).await,
        StatusCode::OK
    );

    // An account demoted while its write waited is a refusal of the act, not
    // a credential gone: the two are answered apart (403 and 401), so the web
    // client does not sign out an administrator who is merely no longer one.
    // Driven at the registry, past the service's own early check, so only the
    // check inside the write can tell them.
    sqlx::query("UPDATE account SET role = 'user' WHERE id = ?")
        .bind(admin.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    let hash = [7u8; 32];
    let demoted = state
        .db
        .create_worker(
            actor,
            waveflow_server::storage::database::NewWorker {
                name: "demoted",
                description: "",
                max_jobs: 1,
                token_hash: &hash,
            },
            now_ms(),
        )
        .await
        .unwrap();
    assert!(matches!(
        demoted,
        waveflow_server::storage::database::WorkerWrite::Refused(
            waveflow_server::storage::database::WorkerRefusal::NotAdmin
        )
    ));
}

/// A `hello` checked against a token that is replaced before it is recorded
/// records nothing: the write is bound to the token that was checked, not
/// only to the worker.
#[tokio::test]
async fn a_hello_checked_before_a_rotation_records_nothing() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_session(&state, "workers-race-admin").await;
    let router = with_workers(&config, &state);
    let worker = register(&router, &admin_token, serde_json::json!({"name": "raced"})).await;
    let id = worker["id"].as_str().unwrap().to_owned();
    let old = worker["secret"].as_str().unwrap().to_owned();

    // The check, as the route makes it, then a rotation before the write.
    let checked = state
        .services
        .authenticate_worker(&old)
        .await
        .unwrap()
        .expect("the token names the worker");
    let rotated = send_json(
        &router,
        "POST",
        &format!("/api/v2/admin/workers/{id}/token"),
        &admin_token,
        None,
    )
    .await;
    assert_eq!(rotated.status(), StatusCode::OK);

    let late = state
        .services
        .worker_hello(
            &checked,
            waveflow_server::services::WorkerHello {
                protocols: vec!["1-draft".into()],
                software_name: "stale-worker".into(),
                software_version: "0.0.1".into(),
                capabilities: vec!["library:deliver".into()],
            },
        )
        .await;
    assert!(matches!(
        late,
        Err(waveflow_server::services::ServiceError::NotFound)
    ));

    let listing =
        json_body(send_json(&router, "GET", "/api/v2/admin/workers", &admin_token, None).await)
            .await;
    let seen = &listing["workers"][0];
    assert!(
        seen["last_seen_at"].is_null(),
        "nothing recorded under the old token"
    );
    assert!(seen["software_name"].is_null());
}

/// The registry is an administrator's, its names are unique however they are
/// spelled, and what it stores is bounded.
#[tokio::test]
async fn the_registry_is_an_administrators_and_holds_its_bounds() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = admin_session(&state, "workers-bounds-admin").await;
    let listener = listener_token(&state, admin).await;
    let router = with_workers(&config, &state);

    let listed = send_json(&router, "GET", "/api/v2/admin/workers", &listener, None).await;
    assert_eq!(listed.status(), StatusCode::FORBIDDEN);
    let registered = send_json(
        &router,
        "POST",
        "/api/v2/admin/workers",
        &listener,
        Some(serde_json::json!({"name": "sneaky"})),
    )
    .await;
    assert_eq!(registered.status(), StatusCode::FORBIDDEN);

    let worker = register(
        &router,
        &admin_token,
        serde_json::json!({"name": "Acquisition"}),
    )
    .await;
    assert_eq!(
        worker["max_jobs"], 4,
        "four jobs at once unless told otherwise"
    );
    let taken = send_json(
        &router,
        "POST",
        "/api/v2/admin/workers",
        &admin_token,
        Some(serde_json::json!({"name": "  acquisition "})),
    )
    .await;
    assert_eq!(taken.status(), StatusCode::CONFLICT);
    let other = register(&router, &admin_token, serde_json::json!({"name": "clips"})).await;
    let renamed = send_json(
        &router,
        "PATCH",
        &format!("/api/v2/admin/workers/{}", other["id"].as_str().unwrap()),
        &admin_token,
        Some(serde_json::json!({"name": "ACQUISITION"})),
    )
    .await;
    assert_eq!(renamed.status(), StatusCode::CONFLICT);

    // Unique whatever the case or the composition, over all of Unicode and
    // not only ASCII.
    let accented = register(&router, &admin_token, serde_json::json!({"name": "Élodie"})).await;
    // Lower case alone keeps `ς` from `Σ` and `ß` from `SS`; the fold does
    // not.
    register(&router, &admin_token, serde_json::json!({"name": "Σ"})).await;
    register(&router, &admin_token, serde_json::json!({"name": "Straße"})).await;
    for name in [
        "élodie",
        "E\u{301}lodie",
        " ÉLODIE ",
        "ς",
        "σ",
        "Strasse",
        "STRASSE",
        // The capital eszett, which has no upper case of its own.
        "STRAẞE",
        // The dotless i, which Unicode keeps apart from `i` but which reads
        // the same in a list: one name here, deliberately.
        "Élodıe",
    ] {
        let taken = send_json(
            &router,
            "POST",
            "/api/v2/admin/workers",
            &admin_token,
            Some(serde_json::json!({"name": name})),
        )
        .await;
        assert_eq!(taken.status(), StatusCode::CONFLICT, "{name}");
    }
    let renamed = send_json(
        &router,
        "PATCH",
        &format!("/api/v2/admin/workers/{}", other["id"].as_str().unwrap()),
        &admin_token,
        Some(serde_json::json!({"name": "ÉLODIE"})),
    )
    .await;
    assert_eq!(renamed.status(), StatusCode::CONFLICT);
    assert_eq!(accented["name"], "Élodie");

    // A valid name whose key NFKC makes far longer than the name itself:
    // registered, and still unique.
    let expanding = "\u{FDFA}".repeat(15);
    register(
        &router,
        &admin_token,
        serde_json::json!({"name": expanding}),
    )
    .await;
    let again = send_json(
        &router,
        "POST",
        "/api/v2/admin/workers",
        &admin_token,
        Some(serde_json::json!({"name": expanding})),
    )
    .await;
    assert_eq!(again.status(), StatusCode::CONFLICT);

    for body in [
        serde_json::json!({"name": "   "}),
        serde_json::json!({"name": "n".repeat(65)}),
        serde_json::json!({"name": "zero", "max_jobs": 0}),
        serde_json::json!({"name": "many", "max_jobs": 65}),
        serde_json::json!({"name": "long", "description": "d".repeat(501)}),
    ] {
        let refused = send_json(
            &router,
            "POST",
            "/api/v2/admin/workers",
            &admin_token,
            Some(body.clone()),
        )
        .await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
}
