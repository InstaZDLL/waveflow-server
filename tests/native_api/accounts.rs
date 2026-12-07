//! Deleting an account from administration: `DELETE /api/v2/admin/users/{username}`.

use super::*;

async fn delete_as(router: &axum::Router, token: &str, username: &str) -> StatusCode {
    let request = Request::delete(format!("/api/v2/admin/users/{username}"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    router.clone().oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn an_administrator_deletes_an_account_and_the_deletion_is_recorded() {
    let (_temp, config, state) = test_app().await;
    let (admin, admin_token) = admin_with_api_token(&state, "deleter").await;
    let password = uuid::Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    let doomed = state
        .db
        .create_account("doomed", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let doomed_token = login_token(&router, "doomed", &password).await;

    // Named with spaces around it, as the other account routes accept, and
    // in another case: the lookup trims and ignores case as they do.
    assert_eq!(
        delete_as(&router, &admin_token, "%20Doomed%20").await,
        StatusCode::NO_CONTENT
    );

    // Its session goes with it.
    let request = Request::get("/api/v2/favorites")
        .header("authorization", format!("Bearer {doomed_token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.clone().oneshot(request).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    // The record names who deleted whom, by name too, since the id alone
    // points at nothing now.
    let (actor, subject, username): (String, String, String) = sqlx::query_as(
        "SELECT actor_user_id, subject_id, json_extract(details_json, '$.username') \
         FROM audit_event WHERE kind = 'account.deleted'",
    )
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(actor, admin.to_string());
    assert_eq!(subject, doomed.to_string());
    assert_eq!(username, "doomed");
    // A second deletion finds nothing.
    assert_eq!(
        delete_as(&router, &admin_token, "doomed").await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn only_another_administrator_deletes_an_account() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_with_api_token(&state, "self-deleter").await;
    let password = uuid::Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    state
        .db
        .create_account("ordinary", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let ordinary_token = login_token(&router, "ordinary", &password).await;

    // Refused as missing, like everything else not the caller's to touch.
    assert_eq!(
        delete_as(&router, &admin_token, "self-deleter").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        delete_as(&router, &ordinary_token, "self-deleter").await,
        StatusCode::FORBIDDEN
    );
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(left, 2, "nothing was deleted");
    let recorded: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM audit_event WHERE kind = 'account.deleted'")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    assert_eq!(recorded, 0, "a refusal records no deletion");
}

/// A library's owner is refused, with a conflict rather than the schema's own
/// refusal, and keeps both the account and the library.
#[tokio::test]
async fn the_owner_of_a_library_is_not_deleted() {
    let (_temp, config, state) = test_app().await;
    let (_admin, admin_token) = admin_with_api_token(&state, "library-deleter").await;
    let password = uuid::Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    let owner = state
        .db
        .create_account("library-owner", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let music = config.data_dir.join("owned-music");
    std::fs::create_dir_all(&music).unwrap();
    state
        .db
        .create_library(
            owner,
            "Owned",
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());

    assert_eq!(
        delete_as(&router, &admin_token, "library-owner").await,
        StatusCode::CONFLICT
    );
    let still: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE username = 'library-owner'")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    assert_eq!(still, 1);
}

/// The credential itself names the account and whether it carries
/// administrative authority: the acquisition sidecar asks this, and a native
/// client gets the same answer.
#[tokio::test]
async fn the_account_route_names_the_caller_and_its_credential() {
    let (_temp, config, state) = test_app().await;
    let (admin_id, admin_token) = admin_with_api_token(&state, "account-admin").await;
    let router = waveflow_server::app(&config, state.clone());

    let body =
        json_body(send_json(&router, "GET", "/api/v2/account", &admin_token, None).await).await;
    assert_eq!(body["id"], admin_id.to_string());
    assert_eq!(body["username"], "account-admin");
    assert_eq!(body["role"], "admin");
    assert_eq!(body["admin"], true);

    // A narrowed token of the same administrator is not administrative: the
    // role alone would have said it was.
    let (_record, scoped) = state
        .services
        .create_api_token(
            admin_id,
            &[],
            "account-admin",
            "read only",
            &["catalog:read".to_owned()],
        )
        .await
        .unwrap();
    let body = json_body(send_json(&router, "GET", "/api/v2/account", &scoped, None).await).await;
    assert_eq!(body["role"], "admin");
    assert_eq!(body["admin"], false);

    let password = uuid::Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    state
        .db
        .create_account("account-listener", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let listener = login_token(&router, "account-listener", &password).await;
    let body = json_body(send_json(&router, "GET", "/api/v2/account", &listener, None).await).await;
    assert_eq!(body["username"], "account-listener");
    assert_eq!(body["role"], "user");
    assert_eq!(body["admin"], false);
}

/// The acquisition UI is offered only when the deployment says the sidecar is
/// there. Off is the default, so a server with no sidecar never sends a client
/// to a route that cannot answer.
#[tokio::test]
async fn capabilities_report_whether_acquisition_is_deployed() {
    let (_temp, config, state) = test_app().await;
    let router = waveflow_server::app(&config, state.clone());
    let body =
        json_body(send_json(&router, "GET", "/api/v2/capabilities", "ignored", None).await).await;
    assert_eq!(body["acquisition"], false);

    let mut settings = (*state.acquisition).clone();
    settings.enabled = true;
    let mut enabled = state;
    enabled.acquisition = std::sync::Arc::new(settings);
    let router = waveflow_server::app(&config, enabled);
    let body =
        json_body(send_json(&router, "GET", "/api/v2/capabilities", "ignored", None).await).await;
    assert_eq!(body["acquisition"], true);
}

/// A client asks what the deployment offers before it signs in; the account
/// answer is the caller's alone. Neither route needs a session to be routed,
/// and only one of them answers without one.
#[tokio::test]
async fn capabilities_are_public_and_account_is_not() {
    let (_temp, config, state) = test_app().await;
    let router = waveflow_server::app(&config, state);

    let response = router
        .clone()
        .oneshot(
            Request::get("/api/v2/capabilities")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = router
        .oneshot(Request::get("/api/v2/account").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
