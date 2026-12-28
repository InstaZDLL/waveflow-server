//! The round trip: `start`, the provider, `complete` (RFC-031 decision 3).

use super::*;

#[tokio::test]
async fn a_sign_in_creates_a_linked_account_and_a_provider_session() {
    let harness = harness(|_| {}).await;
    let response = sign_in(&harness, "subject-ada", "ada", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let cookies: Vec<String> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .collect();
    assert!(
        cookies
            .iter()
            .any(|cookie| cookie.starts_with("waveflow-refresh=")),
        "{cookies:?}"
    );
    let body = json_body(response).await;
    assert_eq!(body["user"]["username"], "ada");
    assert_eq!(body["user"]["role"], "user");
    assert_eq!(body["return_to"], format!("{PUBLIC}/"));
    let access = body["access_token"].as_str().unwrap();

    // The session records that the provider opened it.
    let credential = harness
        .state
        .auth
        .authenticate(access)
        .await
        .unwrap()
        .credential;
    assert_eq!(
        credential,
        waveflow_server::storage::database::CredentialKind::Session(
            waveflow_server::storage::database::SessionOrigin::Oidc
        )
    );
    // Linked by (issuer, sub); a member of no library; audited.
    let (id, _) = account_named(&harness.state, "ada").await.unwrap();
    let linked: (String, String) =
        sqlx::query_as("SELECT issuer, subject FROM account_oidc_identity WHERE user_id = ?")
            .bind(&id)
            .fetch_one(harness.state.db.pool())
            .await
            .unwrap();
    assert_eq!(
        linked,
        (harness.provider.issuer.clone(), "subject-ada".to_owned())
    );
    let memberships: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM library_member WHERE user_id = ?")
            .bind(&id)
            .fetch_one(harness.state.db.pool())
            .await
            .unwrap();
    assert_eq!(memberships, 0);
    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_event WHERE kind = 'oidc.account_created' AND subject_id = ?",
    )
    .bind(&id)
    .fetch_one(harness.state.db.pool())
    .await
    .unwrap();
    assert_eq!(audited, 1);

    // The same identity again is the same account, even with another name.
    let again = sign_in(&harness, "subject-ada", "ada-renamed", json!({})).await;
    assert_eq!(again.status(), StatusCode::OK);
    assert_eq!(json_body(again).await["user"]["username"], "ada");
    assert_eq!(accounts(&harness.state).await, 2);
}

#[tokio::test]
async fn the_return_address_is_carried_and_kept_on_the_public_origin() {
    let harness = harness(|_| {}).await;
    for (asked, answered) in [
        (
            Some("/authorize?client_id=desktop&state=s"),
            format!("{PUBLIC}/authorize?client_id=desktop&state=s"),
        ),
        (Some("//evil.example"), format!("{PUBLIC}/")),
        (Some("/\t/evil.example"), format!("{PUBLIC}/")),
    ] {
        let started = start_with(&harness, asked).await;
        let code = format!("code-{}", Uuid::new_v4());
        let id_token = harness
            .provider
            .id_token(&claims(&harness, &started, "subject-ret", "ret"));
        issue(
            &harness,
            &started,
            &code,
            id_token,
            json!({"sub": "subject-ret"}),
        );
        let response = complete(&harness, &started, &code).await;
        assert_eq!(response.status(), StatusCode::OK, "{asked:?}");
        assert_eq!(
            json_body(response).await["return_to"],
            answered,
            "{asked:?}"
        );
    }
}

#[tokio::test]
async fn nothing_reaches_the_provider_before_the_attempt_checks_out() {
    let harness = harness(|_| {}).await;
    let first = start(&harness).await;
    let second = start(&harness).await;
    let forged = [
        json!({"flow": "not a sealed attempt", "binding": first.body["binding"], "state": first.body["state"], "code": "c"}),
        // Another attempt's flow with this one's state.
        json!({"flow": second.body["flow"], "binding": first.body["binding"], "state": first.body["state"], "code": "c"}),
        // The right flow, another binding.
        json!({"flow": first.body["flow"], "binding": second.body["binding"], "state": first.body["state"], "code": "c"}),
        // The right flow and binding, another state.
        json!({"flow": first.body["flow"], "binding": first.body["binding"], "state": second.body["state"], "code": "c"}),
    ];
    for body in forged {
        let (status, code) = code_of(complete_raw(&harness, body.clone()).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::BAD_REQUEST, "oidc_failed"),
            "{body}"
        );
    }
    assert_eq!(harness.provider.token_requests(), 0);

    // And none of those spent the real attempt, which still completes.
    let code = format!("code-{}", Uuid::new_v4());
    let id_token = harness
        .provider
        .id_token(&claims(&harness, &first, "subject-first", "first"));
    issue(
        &harness,
        &first,
        &code,
        id_token,
        json!({"sub": "subject-first"}),
    );
    assert_eq!(
        complete(&harness, &first, &code).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn an_attempt_is_presented_once() {
    let harness = harness(|_| {}).await;
    let started = start(&harness).await;
    let code = format!("code-{}", Uuid::new_v4());
    let id_token = harness
        .provider
        .id_token(&claims(&harness, &started, "subject-once", "once"));
    issue(
        &harness,
        &started,
        &code,
        id_token,
        json!({"sub": "subject-once"}),
    );

    // Two at once: exactly one reaches the provider.
    let (left, right) = tokio::join!(
        complete(&harness, &started, &code),
        complete(&harness, &started, &code)
    );
    let mut statuses = [left.status(), right.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::BAD_REQUEST]);
    assert_eq!(harness.provider.token_requests(), 1);

    // And afterwards, still once.
    let (status, code) = code_of(complete(&harness, &started, &code).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert_eq!(harness.provider.token_requests(), 1);
}

#[tokio::test]
async fn a_refused_code_spends_the_attempt() {
    let harness = harness(|_| {}).await;
    let started = start(&harness).await;
    // No code registered: the provider refuses it.
    let (status, code) = code_of(complete(&harness, &started, "invented").await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert_eq!(harness.provider.token_requests(), 1);
    // The same attempt with a good code is refused before the provider.
    let id_token = harness
        .provider
        .id_token(&claims(&harness, &started, "subject-spent", "spent"));
    issue(
        &harness,
        &started,
        "late",
        id_token,
        json!({"sub": "subject-spent"}),
    );
    let (status, _) = code_of(complete(&harness, &started, "late").await).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(harness.provider.token_requests(), 1);
}

#[tokio::test]
async fn attempts_in_two_tabs_each_complete_whatever_the_order() {
    let harness = harness(|_| {}).await;
    let first = start(&harness).await;
    let second = start(&harness).await;
    for (started, code, subject) in [
        (&first, "first", "subject-tab-1"),
        (&second, "second", "subject-tab-2"),
    ] {
        let id_token = harness
            .provider
            .id_token(&claims(&harness, started, subject, subject));
        issue(&harness, started, code, id_token, json!({"sub": subject}));
    }
    // The newer one answers first, then the older one, late.
    assert_eq!(
        complete(&harness, &second, "second").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        complete(&harness, &first, "first").await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn invented_codes_from_one_address_reach_the_provider_twenty_times_a_minute() {
    let harness = harness(|_| {}).await;
    for attempt in 0..21 {
        let started = start(&harness).await;
        let (status, code) =
            code_of(complete(&harness, &started, &format!("invented-{attempt}")).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::BAD_REQUEST, "oidc_failed")
        );
    }
    assert_eq!(
        harness.provider.token_requests(),
        20,
        "the twenty-first invented code must not reach the provider"
    );
}

#[tokio::test]
async fn the_provider_answering_an_error_spends_the_attempt() {
    let harness = harness(|_| {}).await;
    let started = start(&harness).await;
    let declined = json!({
        "flow": started.body["flow"],
        "binding": started.body["binding"],
        "state": started.body["state"],
        "error": "access_denied"
    });
    let (status, code) = code_of(complete_raw(&harness, declined.clone()).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_cancelled")
    );
    let (status, code) = code_of(complete_raw(&harness, declined).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert_eq!(harness.provider.token_requests(), 0);
}

#[tokio::test]
async fn the_secret_is_sent_the_way_the_setting_names() {
    let harness = harness(|settings| {
        settings.token_auth_method = TokenAuthMethod::ClientSecretPost;
    })
    .await;
    assert_eq!(
        sign_in(&harness, "subject-post", "post", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let default = super::harness(|_| {}).await;
    assert_eq!(
        sign_in(&default, "subject-basic", "basic", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(harness.provider.knobs.lock().unwrap().client_auth, ["post"]);
    assert_eq!(
        default.provider.knobs.lock().unwrap().client_auth,
        ["basic"]
    );
}

#[tokio::test]
async fn a_document_naming_another_issuer_is_not_used() {
    let harness = harness(|_| {}).await;
    harness
        .provider
        .knobs
        .lock()
        .unwrap()
        .discovery
        .insert("issuer".into(), json!("https://somewhere.else.example"));
    let response = harness
        .router
        .clone()
        .oneshot(browser(
            "/api/v2/web/auth/oidc/start",
            json!({ "purpose": "sign_in", "device_name": "Test browser" }),
        ))
        .await
        .unwrap();
    let (status, code) = code_of(response).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, "oidc_unavailable")
    );
}

#[tokio::test]
async fn the_page_learns_how_to_sign_in_and_the_origin_rule_holds() {
    let harness = harness(|_| {}).await;
    let methods = harness
        .router
        .clone()
        .oneshot(
            Request::get("/api/v2/web/auth/methods")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        json_body(methods).await,
        json!({"password": true, "autostart": false, "oidc": {"name": "Mock IdP", "available_here": true}, "authorization_response_iss_parameter_supported": true, "public_url": PUBLIC})
    );

    // `start` from another origin, or with none, is refused.
    for origin in [Some("http://192.168.1.10:4533"), None] {
        let mut request =
            Request::post("/api/v2/web/auth/oidc/start").header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let response = harness
            .router
            .clone()
            .oneshot(
                request
                    .body(Body::from(
                        json!({"purpose": "sign_in", "device_name": "x"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{origin:?}");
    }

    // Without a provider, nothing is offered and the routes are not there.
    let bare = harness_with(None, MockProvider::start().await, true).await;
    let methods = bare
        .router
        .clone()
        .oneshot(
            Request::get("/api/v2/web/auth/methods")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        json_body(methods).await,
        json!({"password": true, "autostart": false, "oidc": null, "authorization_response_iss_parameter_supported": true, "public_url": PUBLIC})
    );
    let response = bare
        .router
        .clone()
        .oneshot(browser(
            "/api/v2/web/auth/oidc/start",
            json!({"purpose": "sign_in", "device_name": "x"}),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn home_assistant_s_panel_is_told_to_use_the_server_s_address() {
    let harness = harness(|_| {}).await;
    let panel = waveflow_server::ingress_app(harness.router.clone());
    let through_home_assistant = |request: axum::http::request::Builder| {
        request
            .header("x-ingress-path", "/api/hassio_ingress/abcdef")
            .header("x-forwarded-proto", "https")
            .header("origin", "https://homeassistant.local:8123")
            .header("host", "homeassistant.local:8123")
    };
    let methods = panel
        .clone()
        .oneshot(
            through_home_assistant(Request::get("/api/v2/web/auth/methods"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(json_body(methods).await["oidc"]["available_here"], false);
    for uri in [
        "/api/v2/web/auth/oidc/start",
        "/api/v2/web/auth/oidc/complete",
    ] {
        let response = panel
            .clone()
            .oneshot(
                through_home_assistant(Request::post(uri).header("content-type", "application/json"))
                    .body(Body::from(
                        json!({"purpose": "sign_in", "device_name": "x", "flow": "f", "binding": "b", "state": "s"})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let (status, code) = code_of(response).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::CONFLICT, "oidc_unavailable_here"),
            "{uri}"
        );
    }
}

/// The provider's errors take a limiter slot before the `state` is spent:
/// otherwise `start` and a `complete` carrying an invented `error`, over and
/// over, would fill the set of spent states, which then refuses every sign-in.
#[tokio::test]
async fn invented_provider_errors_are_counted_like_invented_codes() {
    let harness = harness(|_| {}).await;
    for _ in 0..20 {
        let started = start(&harness).await;
        let declined = json!({
            "flow": started.body["flow"],
            "binding": started.body["binding"],
            "state": started.body["state"],
            "error": "server_error"
        });
        let (status, _) = code_of(complete_raw(&harness, declined).await).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    // The window is spent: even a genuine code from this address is refused,
    // and never reaches the provider.
    let (status, code) =
        code_of(sign_in(&harness, "subject-after", "after", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert_eq!(harness.provider.token_requests(), 0);
}

/// A provider that sends its headers and then stalls is still bounded by the
/// provider's deadline, headers and body together: the sign-in answers
/// `oidc_unavailable` rather than hanging until the request's own timeout.
#[tokio::test]
async fn a_provider_that_stalls_its_body_is_cut_off() {
    let harness = harness(|_| {}).await;
    harness.provider.knobs.lock().unwrap().stall_token_body = true;
    let started = start(&harness).await;
    let begun = std::time::Instant::now();
    let (status, code) = code_of(complete(&harness, &started, "any-code").await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::SERVICE_UNAVAILABLE, "oidc_unavailable")
    );
    assert!(
        begun.elapsed() < std::time::Duration::from_secs(25),
        "{:?}",
        begun.elapsed()
    );
}

/// A token endpoint refusing this server's own credentials is the operator's
/// to fix: the sign-in is said as unavailable, and no caller is charged a
/// limiter slot for it — twenty-one in a row all reach the provider, where
/// invented codes stop at twenty.
#[tokio::test]
async fn a_refused_client_secret_is_unavailable_and_costs_the_caller_nothing() {
    let harness = harness(|settings| settings.client_secret = "not the secret".into()).await;
    for _ in 0..21 {
        let (status, code) =
            code_of(sign_in(&harness, "subject-client", "client", json!({})).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::SERVICE_UNAVAILABLE, "oidc_unavailable")
        );
    }
    assert_eq!(harness.provider.token_requests(), 21);
}
