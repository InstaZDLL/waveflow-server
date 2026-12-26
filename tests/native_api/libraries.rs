//! The library routes: who may see a library, its lifecycle, and what a foreign
//! one answers.

use super::*;

#[tokio::test]
async fn catalog_and_scan_routes_blur_foreign_libraries() {
    let (_temp, config, state) = test_app().await;
    let password = "correct horse battery staple";
    let hash = security::hash_password(password).unwrap();
    let owner = state
        .db
        .create_account("route-owner", &hash, AccountRole::Admin, now_ms())
        .await
        .unwrap();
    state
        .db
        .create_account("route-intruder", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let music = config.data_dir.join("route-music");
    std::fs::create_dir_all(&music).unwrap();
    write_test_wav(&music.join("Private.wav"));
    write_test_wav(&music.join("Private 2.wav"));
    let root = std::fs::canonicalize(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Private library",
            &root,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    run_scan(
        &state,
        owner,
        LibraryRecord {
            id: library_id,
            name: "Private library".into(),
            root_path: root,
        },
    )
    .await;
    let router = waveflow_server::app(&config, state);
    let owner_token = login_token(&router, "route-owner", password).await;
    let intruder_token = login_token(&router, "route-intruder", password).await;

    let owner_response = router
        .clone()
        .oneshot(
            Request::get(format!("/api/v2/libraries/{library_id}/tracks"))
                .header("authorization", format!("Bearer {owner_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(owner_response.status(), StatusCode::OK);
    assert_eq!(json_body(owner_response).await.as_array().unwrap().len(), 2);

    let page = router
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/v2/libraries/{library_id}/tracks?limit=1&offset=1"
            ))
            .header("authorization", format!("Bearer {owner_token}"))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(json_body(page).await.as_array().unwrap().len(), 1);

    let invalid_page = router
        .clone()
        .oneshot(
            Request::get(format!("/api/v2/libraries/{library_id}/tracks?limit=501"))
                .header("authorization", format!("Bearer {owner_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid_page.status(), StatusCode::UNPROCESSABLE_ENTITY);

    for (method, path) in [
        ("GET", "tracks"),
        ("POST", "scans"),
        // Membership answers 404 for the same reason the others do: telling a
        // stranger who the members are would first tell them the library is
        // there.
        ("GET", "members"),
    ] {
        let uri = format!("/api/v2/libraries/{library_id}/{path}");
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {intruder_token}"))
            .body(Body::empty())
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

/// Who may see a library, and in what standing.
///
/// `PUT` and `DELETE` on `/libraries/{id}/members/{user}` have existed since M4
/// with nothing to read them back, so an interface could grant and revoke
/// without ever showing who already had access — and no client can work that
/// out for itself, since an account's own membership says nothing about anyone
/// else's.
///
/// The refusal side lives in `catalog_and_scan_routes_blur_foreign_libraries`,
/// beside the other routes that answer 404 rather than confirm a library
/// exists. This is the half that says what the route returns when it does.
#[tokio::test]
async fn the_members_route_names_who_may_see_a_library() {
    let (_temp, config, state) = test_app().await;
    let password = "correct horse battery staple";
    let hash = security::hash_password(password).unwrap();
    let owner = state
        .db
        .create_account("member-owner", &hash, AccountRole::Admin, now_ms())
        .await
        .unwrap();
    let guest = state
        .db
        .create_account("member-guest", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let music = config.data_dir.join("member-music");
    std::fs::create_dir_all(&music).unwrap();
    let root = std::fs::canonicalize(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Member library",
            &root,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) \
         VALUES (?, ?, 'listener', ?)",
    )
    .bind(library_id.to_string())
    .bind(guest.to_string())
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();

    let router = waveflow_server::app(&config, state);
    let token = login_token(&router, "member-guest", password).await;
    let response = router
        .clone()
        .oneshot(
            Request::get(format!("/api/v2/libraries/{library_id}/members"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let listed = json_body(response).await;
    let listed = listed.as_array().expect("a list");
    assert_eq!(listed.len(), 2, "the owner and the listener");
    // Ordered by username, so the answer does not depend on insertion order.
    assert_eq!(listed[0]["username"], "member-guest");
    assert_eq!(listed[0]["role"], "listener");
    assert_eq!(listed[1]["username"], "member-owner");
    assert_eq!(listed[1]["role"], "owner");
    // A listener sees the list: the route is about who may read the library,
    // and every member may ask. Restricting it to owners would leave a
    // listener unable to tell whether a library is shared at all.
    assert_eq!(listed[0]["user_id"], guest.to_string());

    // A library nobody has answers the same 404 as one the caller cannot see,
    // so the two cannot be told apart from outside.
    let missing = router
        .oneshot(
            Request::get("/api/v2/libraries/00000000-0000-4000-8000-000000000000/members")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

/// An account written straight into the table, with an API token minted for
/// it at run time: these routes need a bearer, never a password.
pub(super) async fn account_with_token(
    state: &waveflow_server::AppState,
    username: &str,
    role: &str,
) -> (uuid::Uuid, String) {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-signs-in-by-token-only', ?, 0, ?, ?)",
    )
    .bind(id.to_string())
    .bind(username)
    .bind(role)
    .bind(now_ms())
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();
    let token = security::generate_token("wfapi_");
    state
        .db
        .create_api_token(
            waveflow_server::storage::database::NewApiToken {
                actor_id: id,
                user_id: id,
                name: "lifecycle",
                token_hash: &security::token_hash(&token),
                scopes: &[],
                expires_at: None,
                authorizing_token_id: None,
            },
            now_ms(),
        )
        .await
        .unwrap();
    (id, token)
}

fn bearer_json(method: &str, uri: &str, token: &str, body: serde_json::Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

/// RFC-021 over HTTP: the routes of a library's lifecycle and of its missing
/// tracks, who each one answers, and the confirmation a deletion carries.
#[tokio::test]
async fn the_library_lifecycle_routes_answer_by_standing() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = account_with_token(&state, "lifecycle-admin", "admin").await;
    let (owner, owner_token) = account_with_token(&state, "lifecycle-owner", "user").await;
    let (listener, listener_token) = account_with_token(&state, "lifecycle-listener", "user").await;
    let music = config.data_dir.join("lifecycle-music");
    std::fs::create_dir_all(&music).unwrap();
    write_test_wav(&music.join("Only.wav"));
    let root = std::fs::canonicalize(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Lifecycle",
            &root,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    state
        .db
        .add_library_member(
            owner,
            library_id,
            listener,
            waveflow_server::storage::database::LibraryRole::Listener,
            now_ms(),
        )
        .await
        .unwrap();
    run_scan(
        &state,
        owner,
        LibraryRecord {
            id: library_id,
            name: "Lifecycle".into(),
            root_path: root.clone(),
        },
    )
    .await;
    let router = waveflow_server::app(&config, state);
    let library = format!("/api/v2/libraries/{library_id}");
    let send = |request: Request<Body>| {
        let router = router.clone();
        async move { router.oneshot(request).await.unwrap() }
    };

    // The owner renames; a listener cannot even see that there is something
    // to rename; the path is an administrator's.
    let renamed = send(bearer_json(
        "PATCH",
        &library,
        &owner_token,
        serde_json::json!({"name": "Renamed"}),
    ))
    .await;
    assert_eq!(renamed.status(), StatusCode::OK);
    assert!(json_body(renamed).await["scan_id"].is_null());
    let refused = send(bearer_json(
        "PATCH",
        &library,
        &listener_token,
        serde_json::json!({"name": "Mine"}),
    ))
    .await;
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    let repath = send(bearer_json(
        "PATCH",
        &library,
        &owner_token,
        serde_json::json!({"path": root.to_string_lossy()}),
    ))
    .await;
    assert_eq!(repath.status(), StatusCode::FORBIDDEN);
    let settings = send(bearer_json(
        "GET",
        &format!("{library}/settings"),
        &owner_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(settings.status(), StatusCode::FORBIDDEN);
    let settings = send(bearer_json(
        "GET",
        &format!("{library}/settings"),
        &admin_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(settings.status(), StatusCode::OK);
    let settings = json_body(settings).await;
    assert_eq!(settings["name"], "Renamed");
    assert_eq!(settings["follow_links"], false);

    // Missing tracks: the owner reads them, a listener does not, and a purge
    // that names nothing purges nothing.
    std::fs::remove_file(root.join("Only.wav")).unwrap();
    let scan = send(bearer_json(
        "POST",
        &format!("{library}/scans"),
        &owner_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(scan.status(), StatusCode::ACCEPTED);
    let scan_id = json_body(scan).await["scan_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Until the scan ends, and only a completed one counts: a failed or
    // unfinished scan would leave the assertions below reading a catalogue
    // halfway written.
    let mut status = serde_json::Value::Null;
    for _ in 0..500 {
        let job = send(bearer_json(
            "GET",
            &format!("/api/v2/scans/{scan_id}"),
            &owner_token,
            serde_json::json!({}),
        ))
        .await;
        status = json_body(job).await["status"].clone();
        if status == "completed" || status == "failed" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(status, "completed", "the scan did not complete");
    let missing = send(bearer_json(
        "GET",
        &format!("{library}/unavailable-tracks"),
        &owner_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(missing.status(), StatusCode::OK);
    let missing = json_body(missing).await;
    assert_eq!(missing["total"], 1);
    assert_eq!(missing["tracks"][0]["relative_path"], "Only.wav");
    let hidden = send(bearer_json(
        "GET",
        &format!("{library}/unavailable-tracks"),
        &listener_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
    let neither = send(bearer_json(
        "POST",
        &format!("{library}/unavailable-tracks/purge"),
        &owner_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(neither.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let purged = send(bearer_json(
        "POST",
        &format!("{library}/unavailable-tracks/purge"),
        &owner_token,
        serde_json::json!({"all": true}),
    ))
    .await;
    assert_eq!(purged.status(), StatusCode::OK);
    assert_eq!(json_body(purged).await["purged"], 1);

    // A deletion is an administrator's, and carries the name it deletes.
    let by_owner = send(bearer_json(
        "DELETE",
        &library,
        &owner_token,
        serde_json::json!({"confirm": "Renamed"}),
    ))
    .await;
    assert_eq!(by_owner.status(), StatusCode::FORBIDDEN);
    let unconfirmed = send(bearer_json(
        "DELETE",
        &library,
        &admin_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(unconfirmed.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let mistyped = send(bearer_json(
        "DELETE",
        &library,
        &admin_token,
        serde_json::json!({"confirm": "renamed"}),
    ))
    .await;
    assert_eq!(mistyped.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let deleted = send(bearer_json(
        "DELETE",
        &library,
        &admin_token,
        serde_json::json!({"confirm": "Renamed"}),
    ))
    .await;
    assert_eq!(deleted.status(), StatusCode::OK);
    let listed = send(bearer_json(
        "GET",
        "/api/v2/libraries",
        &owner_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(json_body(listed).await, serde_json::json!([]));
    let again = send(bearer_json(
        "DELETE",
        &library,
        &admin_token,
        serde_json::json!({"confirm": "Renamed"}),
    ))
    .await;
    assert_eq!(again.status(), StatusCode::NOT_FOUND);
}

/// An administrator's account is not enough: a token whose scopes stop short
/// of `admin` acts with the account's memberships only, so it cannot rename,
/// purge or delete a library its account is not a member of — while the same
/// account on an unrestricted credential can.
#[tokio::test]
async fn a_narrowed_admin_token_has_no_say_over_a_foreign_library() {
    let (_temp, config, state) = test_app().await;
    let (admin, full_token) = account_with_token(&state, "scoped-admin", "admin").await;
    let (owner, _) = account_with_token(&state, "scoped-owner", "user").await;
    let write_token = security::generate_token("wfapi_");
    state
        .db
        .create_api_token(
            waveflow_server::storage::database::NewApiToken {
                actor_id: admin,
                user_id: admin,
                name: "write only",
                token_hash: &security::token_hash(&write_token),
                scopes: &["write".to_owned()],
                expires_at: None,
                authorizing_token_id: None,
            },
            now_ms(),
        )
        .await
        .unwrap();
    let music = config.data_dir.join("scoped-music");
    std::fs::create_dir_all(&music).unwrap();
    let root = std::fs::canonicalize(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Foreign",
            &root,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let library = format!("/api/v2/libraries/{library_id}");
    let send = |request: Request<Body>| {
        let router = router.clone();
        async move { router.oneshot(request).await.unwrap().status() }
    };

    assert_eq!(
        send(bearer_json(
            "PATCH",
            &library,
            &write_token,
            serde_json::json!({"name": "Taken"}),
        ))
        .await,
        StatusCode::NOT_FOUND,
        "a narrowed token renamed a library its account is not a member of"
    );
    assert_eq!(
        send(bearer_json(
            "POST",
            &format!("{library}/unavailable-tracks/purge"),
            &write_token,
            serde_json::json!({"all": true}),
        ))
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(bearer_json(
            "GET",
            &format!("{library}/unavailable-tracks"),
            &write_token,
            serde_json::json!({}),
        ))
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(bearer_json(
            "DELETE",
            &library,
            &write_token,
            serde_json::json!({"confirm": "Foreign"}),
        ))
        .await,
        StatusCode::FORBIDDEN
    );
    let name: String = sqlx::query_scalar("SELECT name FROM library WHERE id = ?")
        .bind(library_id.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(name, "Foreign");

    // The same account, unrestricted: its authority is an administrator's.
    assert_eq!(
        send(bearer_json(
            "PATCH",
            &library,
            &full_token,
            serde_json::json!({"name": "Renamed by the operator"}),
        ))
        .await,
        StatusCode::OK
    );
    assert_eq!(
        send(bearer_json(
            "DELETE",
            &library,
            &full_token,
            serde_json::json!({"confirm": "Renamed by the operator"}),
        ))
        .await,
        StatusCode::OK
    );
}

/// RFC-008 decision 1 from the web: an administrator opens a library to
/// uploads, and closes it, without the command line. The switch was CLI-only,
/// so a fresh install could not receive a file until someone found
/// `library set-uploads`.
#[tokio::test]
async fn an_administrator_opens_and_closes_a_library_to_uploads() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = account_with_token(&state, "uploads-admin", "admin").await;
    let (owner, owner_token) = account_with_token(&state, "uploads-owner", "user").await;
    let music = config.data_dir.join("uploads-music");
    std::fs::create_dir_all(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Uploads",
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let library = format!("/api/v2/libraries/{library_id}");
    let send = |request: Request<Body>| {
        let router = router.clone();
        async move { router.oneshot(request).await.unwrap() }
    };
    let accepts = || async {
        sqlx::query_scalar::<_, i64>("SELECT accepts_uploads FROM library WHERE id = ?")
            .bind(library_id.to_string())
            .fetch_one(state.db.pool())
            .await
            .unwrap()
    };
    let audited = |kind: &'static str| {
        let pool = state.db.pool().clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM audit_event WHERE kind = ?")
                .bind(kind)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };

    // The owner may rename the library, not open it: whether the server
    // writes into the folder is the operator's call.
    let refused = send(bearer_json(
        "PATCH",
        &library,
        &owner_token,
        serde_json::json!({"accepts_uploads": true}),
    ))
    .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(accepts().await, 0);

    // Opened while the library is being scanned, as the first library is
    // right after setup: the switch changes nothing of the walk, so it does
    // not wait for it. A change that does still waits.
    let scanning = state.scanner.try_lock_library(library_id).unwrap();
    let opened = send(bearer_json(
        "PATCH",
        &library,
        &admin_token,
        serde_json::json!({"accepts_uploads": true}),
    ))
    .await;
    assert_eq!(opened.status(), StatusCode::OK);
    assert!(
        json_body(opened).await["scan_id"].is_null(),
        "it queues no scan"
    );
    let rewatch = send(bearer_json(
        "PATCH",
        &library,
        &admin_token,
        serde_json::json!({"watch": false}),
    ))
    .await;
    assert_eq!(rewatch.status(), StatusCode::CONFLICT);
    drop(scanning);
    assert_eq!(accepts().await, 1);
    assert_eq!(audited("library.uploads_opened").await, 1);

    let settings = send(bearer_json(
        "GET",
        &format!("{library}/settings"),
        &admin_token,
        serde_json::json!({}),
    ))
    .await;
    assert_eq!(json_body(settings).await["accepts_uploads"], true);

    // Opening an open library again changes nothing and writes no entry.
    let again = send(bearer_json(
        "PATCH",
        &library,
        &admin_token,
        serde_json::json!({"accepts_uploads": true}),
    ))
    .await;
    assert_eq!(again.status(), StatusCode::OK);
    assert_eq!(audited("library.uploads_opened").await, 1);

    let closed = send(bearer_json(
        "PATCH",
        &library,
        &admin_token,
        serde_json::json!({"accepts_uploads": false}),
    ))
    .await;
    assert_eq!(closed.status(), StatusCode::OK);
    assert_eq!(accepts().await, 0);
    assert_eq!(audited("library.uploads_closed").await, 1);

    // The command line's door is the same write: closing a closed library
    // writes nothing, and opening it writes the one entry the web would.
    for open in [false, true, true] {
        assert!(state
            .db
            .set_library_accepts_uploads(admin, library_id, open, now_ms())
            .await
            .unwrap());
    }
    assert_eq!(accepts().await, 1);
    assert_eq!(audited("library.uploads_closed").await, 1);
    assert_eq!(audited("library.uploads_opened").await, 2);
}

/// A root that holds a folder the server writes to is refused, created or
/// moved: `/` holds the data directory, and the watcher then answered the
/// database's own writes with scans for ever. A root kept inside the data
/// directory is not such a root, and stays allowed.
#[tokio::test]
async fn a_root_that_holds_the_data_directory_is_refused() {
    let (temp, config, state) = test_app().await;
    let (_admin, admin_token) = account_with_token(&state, "roots-admin", "admin").await;
    let music = config.data_dir.join("roots-music");
    std::fs::create_dir_all(&music).unwrap();
    let router = waveflow_server::app(&config, state);
    let send = |request: Request<Body>| {
        let router = router.clone();
        async move { router.oneshot(request).await.unwrap() }
    };
    let create = |path: &std::path::Path| {
        bearer_json(
            "POST",
            "/api/v2/libraries",
            &admin_token,
            serde_json::json!({
                "name": "Roots",
                "path": path.to_string_lossy(),
                "visibility": "private",
            }),
        )
    };

    for holds in [temp.path(), config.data_dir.as_path()] {
        let refused = send(create(holds)).await;
        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{} holds the data directory",
            holds.display()
        );
    }
    let created = send(create(&music)).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let library_id = json_body(created).await["library_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let moved = send(bearer_json(
        "PATCH",
        &format!("/api/v2/libraries/{library_id}"),
        &admin_token,
        serde_json::json!({"path": temp.path().to_string_lossy()}),
    ))
    .await;
    assert_eq!(moved.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// RFC-036 decision 1: a library is opened to uploads only where the server
/// can write. The managed folder's name is taken by a file here, which
/// refuses the server on every system and under every account, root
/// included, where a mode bit would not.
#[tokio::test]
async fn a_library_whose_folder_cannot_be_written_is_not_opened_to_uploads() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = account_with_token(&state, "writable-admin", "admin").await;
    let music = std::fs::canonicalize({
        let music = config.data_dir.join("writable-music");
        std::fs::create_dir_all(&music).unwrap();
        music
    })
    .unwrap();
    let library_id = state
        .db
        .create_library(
            admin,
            "Writable",
            &music,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let library = format!("/api/v2/libraries/{library_id}");
    let open = || {
        let router = router.clone();
        let request = bearer_json(
            "PATCH",
            &library,
            &admin_token,
            serde_json::json!({"accepts_uploads": true}),
        );
        async move { router.oneshot(request).await.unwrap() }
    };
    let accepts = || async {
        sqlx::query_scalar::<_, i64>("SELECT accepts_uploads FROM library WHERE id = ?")
            .bind(library_id.to_string())
            .fetch_one(state.db.pool())
            .await
            .unwrap()
    };
    let managed = music.join(".waveflow-managed");

    std::fs::write(&managed, b"in the way").unwrap();
    let refused = open().await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(json_body(refused).await["code"], "library_not_writable");
    assert_eq!(accepts().await, 0, "the library stays closed");
    assert_eq!(
        std::fs::read(&managed).unwrap(),
        b"in the way",
        "what stood there is left as it was"
    );

    // The same root once it can be written: opened, with the folder made
    // and nothing of the probe left in it.
    std::fs::remove_file(&managed).unwrap();
    assert_eq!(open().await.status(), StatusCode::OK);
    assert_eq!(accepts().await, 1);
    assert!(managed.is_dir());
    assert_eq!(std::fs::read_dir(&managed).unwrap().count(), 0);

    // An open library whose folder stops being writable is still closed
    // without a probe: closing spends nothing.
    std::fs::remove_dir(&managed).unwrap();
    std::fs::write(&managed, b"in the way").unwrap();
    let closed = router
        .clone()
        .oneshot(bearer_json(
            "PATCH",
            &library,
            &admin_token,
            serde_json::json!({"accepts_uploads": false}),
        ))
        .await
        .unwrap();
    assert_eq!(closed.status(), StatusCode::OK);
    assert_eq!(accepts().await, 0);

    // A root that is not there is refused too, and is not made.
    std::fs::remove_file(&managed).unwrap();
    std::fs::remove_dir(&music).unwrap();
    assert_eq!(open().await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!music.exists(), "a missing root is never created");
}

/// RFC-036 decision 1, for a move: an open library is tried at the folder it
/// is moved to, and one that refuses keeps it where it was.
#[tokio::test]
async fn an_open_library_is_not_moved_to_a_folder_that_cannot_be_written() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = account_with_token(&state, "move-admin", "admin").await;
    let folder = |name: &str| {
        let folder = config.data_dir.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap()
    };
    let music = folder("move-music");
    let elsewhere = folder("move-elsewhere");
    let library_id = state
        .db
        .create_library(admin, "Moved", &music, LibraryVisibility::Private, now_ms())
        .await
        .unwrap();
    // Opened by the command line's door, which tries nothing.
    state
        .db
        .set_library_accepts_uploads(admin, library_id, true, now_ms())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let library = format!("/api/v2/libraries/{library_id}");
    let move_there = || {
        let router = router.clone();
        let request = bearer_json(
            "PATCH",
            &library,
            &admin_token,
            serde_json::json!({"path": elsewhere.to_string_lossy()}),
        );
        async move { router.oneshot(request).await.unwrap() }
    };
    let root = || async {
        sqlx::query_scalar::<_, String>("SELECT root_path FROM library WHERE id = ?")
            .bind(library_id.to_string())
            .fetch_one(state.db.pool())
            .await
            .unwrap()
    };
    let managed = elsewhere.join(".waveflow-managed");

    std::fs::write(&managed, b"in the way").unwrap();
    let refused = move_there().await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(json_body(refused).await["code"], "library_not_writable");
    assert_eq!(root().await, music.to_string_lossy(), "it has not moved");

    std::fs::remove_file(&managed).unwrap();
    assert_eq!(move_there().await.status(), StatusCode::OK);
    assert_eq!(root().await, elsewhere.to_string_lossy());
    assert!(managed.is_dir());
}

/// The check runs with the server's rights in a folder other people fill, at
/// every boot: a link left there must not aim its write somewhere else. One in
/// place of the managed folder refuses the library, and one inside it is left
/// alone, never written through.
#[cfg(unix)]
#[tokio::test]
async fn the_write_check_follows_no_link_out_of_the_library() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = account_with_token(&state, "link-admin", "admin").await;
    let folder = |name: &str| {
        let folder = config.data_dir.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap()
    };
    let music = folder("link-music");
    let outside = folder("link-outside");
    let victim = outside.join("victim");
    std::fs::write(&victim, b"not the server's to empty").unwrap();
    let library_id = state
        .db
        .create_library(
            admin,
            "Linked",
            &music,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let library = format!("/api/v2/libraries/{library_id}");
    let open = || {
        let router = router.clone();
        let request = bearer_json(
            "PATCH",
            &library,
            &admin_token,
            serde_json::json!({"accepts_uploads": true}),
        );
        async move { router.oneshot(request).await.unwrap() }
    };
    let managed = music.join(".waveflow-managed");

    // The managed folder itself is a link to a folder elsewhere.
    std::os::unix::fs::symlink(&outside, &managed).unwrap();
    let refused = open().await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(json_body(refused).await["code"], "library_not_writable");
    assert_eq!(
        std::fs::read_dir(&outside).unwrap().count(),
        1,
        "nothing was written through the link"
    );
    std::fs::remove_file(&managed).unwrap();

    // A link to a file elsewhere, inside the folder: the check draws a name
    // of its own and opens nothing that is already there, so the file keeps
    // every byte, the link stays, and the library opens.
    std::fs::create_dir(&managed).unwrap();
    std::os::unix::fs::symlink(&victim, managed.join("write-check.probe")).unwrap();
    assert_eq!(open().await.status(), StatusCode::OK);
    assert_eq!(
        std::fs::read(&victim).unwrap(),
        b"not the server's to empty"
    );
    assert_eq!(std::fs::read_dir(&managed).unwrap().count(), 1);
}
