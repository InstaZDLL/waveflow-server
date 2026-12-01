//! Which account an identity is, and who may enter (RFC-031 decisions 4 and 6).

use super::*;

#[tokio::test]
async fn a_username_already_taken_is_never_taken_over() {
    let harness = harness(|_| {}).await;
    // `first-admin` exists. An identity whose username claim names it — in
    // another case too — signs in as nobody, and the account is untouched.
    for claimed in ["first-admin", "FIRST-ADMIN"] {
        let (status, code) =
            code_of(sign_in(&harness, "subject-impostor", claimed, json!({})).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::FORBIDDEN, "oidc_account_unavailable"),
            "{claimed}"
        );
    }
    let links: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account_oidc_identity")
        .fetch_one(harness.state.db.pool())
        .await
        .unwrap();
    assert_eq!(links, 0);
    assert_eq!(accounts(&harness.state).await, 1);
}

#[tokio::test]
async fn an_identity_that_cannot_become_an_account_is_refused_alike() {
    // Auto-creation off.
    let harness = harness(|settings| settings.auto_create = false).await;
    let (status, code) =
        code_of(sign_in(&harness, "subject-new", "newcomer", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_account_unavailable")
    );
    assert_eq!(accounts(&harness.state).await, 1);

    // A username claim missing, or not a valid username.
    let harness = super::harness(|_| {}).await;
    for claims in [
        json!({"preferred_username": null}),
        json!({"preferred_username": "no spaces allowed"}),
    ] {
        let (status, code) =
            code_of(sign_in(&harness, "subject-unnamed", "x", claims.clone()).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::FORBIDDEN, "oidc_account_unavailable"),
            "{claims}"
        );
    }
    assert_eq!(accounts(&harness.state).await, 1);
}

#[tokio::test]
async fn no_ordinary_sign_in_makes_the_first_account() {
    // An instance with no account yet: the first one is setup's.
    let provider = MockProvider::start().await;
    let settings = OidcSettings {
        issuer: provider.issuer.clone(),
        client_id: CLIENT_ID.into(),
        client_secret: CLIENT_SECRET.into(),
        scopes: vec!["openid".into()],
        name: "Mock IdP".into(),
        username_claim: "preferred_username".into(),
        groups_claim: "groups".into(),
        allowed_groups: Vec::new(),
        admin_group: Some("admins".into()),
        auto_create: true,
        token_auth_method: TokenAuthMethod::ClientSecretBasic,
        only: false,
        autostart: false,
        end_session: false,
        post_logout_redirect_uri: format!("{PUBLIC}/login"),
        redirect_uri: format!("{PUBLIC}/login/oidc"),
    };
    let harness = harness_with(Some(settings), provider, false).await;
    let (status, code) = code_of(
        sign_in(
            &harness,
            "subject-early",
            "early",
            json!({"groups": ["admins"]}),
        )
        .await,
    )
    .await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_account_unavailable")
    );
    assert_eq!(
        accounts(&harness.state).await,
        0,
        "nothing may be created before setup"
    );
}

#[tokio::test]
async fn a_disabled_linked_account_is_refused() {
    let harness = harness(|_| {}).await;
    assert_eq!(
        sign_in(&harness, "subject-off", "switched-off", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let (id, _) = account_named(&harness.state, "switched-off").await.unwrap();
    set_disabled(&harness.state, id.parse().unwrap(), true).await;
    let (status, code) =
        code_of(sign_in(&harness, "subject-off", "switched-off", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_account_unavailable")
    );
}

#[tokio::test]
async fn the_allowed_groups_are_checked_at_every_sign_in() {
    let harness = harness(|settings| settings.allowed_groups = vec!["music".into()]).await;
    let (status, code) = code_of(
        sign_in(
            &harness,
            "subject-outsider",
            "outsider",
            json!({"groups": ["Music"]}),
        )
        .await,
    )
    .await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_not_allowed"),
        "groups compare exactly, case included"
    );
    assert!(account_named(&harness.state, "outsider").await.is_none());

    assert_eq!(
        sign_in(
            &harness,
            "subject-member",
            "member",
            json!({"groups": ["music"]})
        )
        .await
        .status(),
        StatusCode::OK
    );
    // Taken out of the group: refused at the next sign-in.
    let (status, code) =
        code_of(sign_in(&harness, "subject-member", "member", json!({"groups": []})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_not_allowed")
    );
}

#[tokio::test]
async fn groups_sent_only_by_userinfo_count() {
    // Authelia's recent versions put groups in userinfo alone.
    let harness = harness(|settings| settings.allowed_groups = vec!["music".into()]).await;
    let started = start(&harness).await;
    let id_token =
        harness
            .provider
            .id_token(&claims(&harness, &started, "subject-info", "from-userinfo"));
    issue(
        &harness,
        &started,
        "code-info",
        id_token,
        json!({"sub": "subject-info", "groups": ["music"]}),
    );
    assert_eq!(
        complete(&harness, &started, "code-info").await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn the_admin_group_sets_the_role_and_never_strands_the_instance() {
    let harness = harness(|settings| settings.admin_group = Some("admins".into())).await;
    // In the group at creation: an administrator.
    let response = sign_in(
        &harness,
        "subject-boss",
        "boss",
        json!({"groups": ["admins"]}),
    )
    .await;
    assert_eq!(json_body(response).await["user"]["role"], "admin");
    // Out of it at the next sign-in: demoted, and audited.
    let response = sign_in(&harness, "subject-boss", "boss", json!({"groups": []})).await;
    assert_eq!(json_body(response).await["user"]["role"], "user");
    let (boss, _) = account_named(&harness.state, "boss").await.unwrap();
    let changes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_event WHERE kind = 'oidc.role_changed' AND subject_id = ?",
    )
    .bind(&boss)
    .fetch_one(harness.state.db.pool())
    .await
    .unwrap();
    assert_eq!(changes, 1);

    // The role of a linked account is the provider's: a change by hand is
    // refused, asking for the role it has is not.
    let (_, token) = admin_with_api_token(&harness.state, "hand-admin").await;
    let refused = send_json(
        &harness.router,
        "PATCH",
        "/api/v2/admin/users/boss",
        &token,
        Some(json!({"role": "admin"})),
    )
    .await;
    let (status, code) = code_of(refused).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "role_managed_by_provider")
    );
    let same = send_json(
        &harness.router,
        "PATCH",
        "/api/v2/admin/users/boss",
        &token,
        Some(json!({"role": "user"})),
    )
    .await;
    assert_eq!(same.status(), StatusCode::OK);
    // An account that is not linked is WaveFlow's to manage, as before.
    let unlinked = send_json(
        &harness.router,
        "PATCH",
        "/api/v2/admin/users/first-admin",
        &token,
        Some(json!({"role": "user"})),
    )
    .await;
    assert_eq!(unlinked.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_last_administrator_is_never_demoted_by_the_group() {
    let harness = harness(|settings| settings.admin_group = Some("admins".into())).await;
    assert_eq!(
        json_body(
            sign_in(
                &harness,
                "subject-only",
                "only-admin",
                json!({"groups": ["admins"]})
            )
            .await
        )
        .await["user"]["role"],
        "admin"
    );
    // Leave `only-admin` as the instance's only enabled administrator.
    let (first, _) = account_named(&harness.state, "first-admin").await.unwrap();
    set_disabled(&harness.state, first.parse().unwrap(), true).await;
    let response = sign_in(
        &harness,
        "subject-only",
        "only-admin",
        json!({"groups": []}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["user"]["role"], "admin");
}

/// Two first sign-ins of one identity at once — two tabs — make one account,
/// and both sign in to it: the link is asked again under the writer gate.
#[tokio::test]
async fn two_first_sign_ins_of_one_identity_make_one_account() {
    let harness = harness(|_| {}).await;
    let (left, right) = tokio::join!(
        sign_in(&harness, "subject-twice", "twice", json!({})),
        sign_in(&harness, "subject-twice", "twice", json!({}))
    );
    assert_eq!(left.status(), StatusCode::OK);
    assert_eq!(right.status(), StatusCode::OK);
    assert_eq!(accounts(&harness.state).await, 2);
}
