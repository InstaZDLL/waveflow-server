//! The web sign-out that says whose session it means (issue #607): the
//! browser's cookie is shared by every tab, so a page names the account it
//! shows, and the server ends that account's session or nothing.

use super::*;

const ORIGIN: &str = "http://waveflow.test";

struct Signed {
    /// `waveflow-refresh=…; waveflow-csrf=…`, as the browser sends them back.
    cookies: String,
    csrf: String,
    user: String,
}

/// A server and the passwords of two accounts on it.
async fn server() -> (tempfile::TempDir, axum::Router, String, String) {
    let (temp, config, state) = test_app().await;
    let mut passwords = Vec::new();
    for name in ["first-listener", "second-listener"] {
        let password = Uuid::new_v4().to_string();
        state
            .db
            .create_account(
                name,
                &security::hash_password(&password).unwrap(),
                AccountRole::User,
                now_ms(),
            )
            .await
            .unwrap();
        passwords.push(password);
    }
    let second = passwords.pop().unwrap();
    let first = passwords.pop().unwrap();
    (temp, waveflow_server::app(&config, state), first, second)
}

fn cookies_of(response: &axum::response::Response) -> (String, String) {
    let pair = |name: &str| {
        response
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|value| value.to_str().unwrap())
            .find(|cookie| cookie.starts_with(name))
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned()
    };
    let csrf = pair("waveflow-csrf=");
    let value = csrf.split_once('=').unwrap().1.to_owned();
    (format!("{}; {csrf}", pair("waveflow-refresh=")), value)
}

async fn sign_in(router: &axum::Router, username: &str, password: &str) -> Signed {
    let mut request = json_request(
        "/api/v2/web/auth/login",
        serde_json::json!({
            "username": username,
            "password": password,
            "device_name": "Sign-out test"
        }),
    );
    let headers = request.headers_mut();
    headers.insert("origin", ORIGIN.parse().unwrap());
    headers.insert("host", "waveflow.test".parse().unwrap());
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let (cookies, csrf) = cookies_of(&response);
    let user = json_body(response).await["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    Signed {
        cookies,
        csrf,
        user,
    }
}

fn browser(path: &str, signed: &Signed) -> axum::http::request::Builder {
    Request::post(path)
        .header("origin", ORIGIN)
        .header("host", "waveflow.test")
        .header("cookie", &signed.cookies)
        .header("x-waveflow-csrf", &signed.csrf)
}

async fn sign_out(
    router: &axum::Router,
    signed: &Signed,
    account: Option<&str>,
) -> axum::response::Response {
    let mut request = browser("/api/v2/web/auth/logout", signed);
    if let Some(account) = account {
        request = request.header("x-waveflow-account", account);
    }
    router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

/// Whether the session behind these cookies is still live: a renewal says.
async fn renews(router: &axum::Router, signed: &Signed) -> axum::response::Response {
    router
        .clone()
        .oneshot(
            browser("/api/v2/web/auth/refresh", signed)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

fn expires_cookies(response: &axum::response::Response) -> usize {
    response.headers().get_all("set-cookie").iter().count()
}

/// The page names the account it shows, the cookie is that account's: the
/// session is ended and the cookies go.
#[tokio::test]
async fn a_sign_out_that_names_its_own_account_ends_the_session() {
    let (_temp, router, first, _second) = server().await;
    let signed = sign_in(&router, "first-listener", &first).await;
    let response = sign_out(&router, &signed, Some(&signed.user)).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(expires_cookies(&response), 2);
    assert_eq!(
        renews(&router, &signed).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

/// Another tab has signed another account in since the page was drawn: the
/// cookie the sign-out comes with is that account's. It names the first, so
/// nothing is ended and the cookies stay.
#[tokio::test]
async fn a_sign_out_does_not_end_another_accounts_session() {
    let (_temp, router, first, second) = server().await;
    let shown = sign_in(&router, "first-listener", &first).await;
    let in_the_cookie = sign_in(&router, "second-listener", &second).await;
    let response = sign_out(&router, &in_the_cookie, Some(&shown.user)).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(expires_cookies(&response), 0);
    assert_eq!(json_body(response).await["code"], "session_changed");
    // Both are still signed in.
    assert_eq!(
        renews(&router, &in_the_cookie).await.status(),
        StatusCode::OK
    );
    assert_eq!(renews(&router, &shown).await.status(), StatusCode::OK);
}

/// A renewal crossed the sign-out: the token it left with names no session
/// any more, while the renewed one is live. Answering "signed out" there, and
/// expiring the cookies, would leave a live session nobody could end.
#[tokio::test]
async fn a_sign_out_a_renewal_crossed_is_refused_and_keeps_the_cookies() {
    let (_temp, router, first, _second) = server().await;
    let before = sign_in(&router, "first-listener", &first).await;
    let renewed = renews(&router, &before).await;
    assert_eq!(renewed.status(), StatusCode::OK);
    let (cookies, csrf) = cookies_of(&renewed);
    let after = Signed {
        cookies,
        csrf,
        user: before.user.clone(),
    };

    let response = sign_out(&router, &before, Some(&before.user)).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(expires_cookies(&response), 0);
    assert_eq!(json_body(response).await["code"], "session_changed");
    // The renewed session answers a sign-out sent with its own cookies.
    let response = sign_out(&router, &after, Some(&after.user)).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

/// A page that names nobody is answered as it always was, whatever the
/// cookie holds, and a name that is no account id is refused as such.
#[tokio::test]
async fn a_sign_out_that_names_nobody_is_answered_as_before() {
    let (_temp, router, first, _second) = server().await;
    let signed = sign_in(&router, "first-listener", &first).await;
    let response = sign_out(&router, &signed, Some("not-an-account")).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    // Nothing was ended. The renewal that shows it rotates the token, which
    // leaves `signed` holding one that names no session any more: sent with
    // no account named, the sign-out answers done and expires the cookies,
    // as it did before a page could say whose session it meant.
    assert_eq!(renews(&router, &signed).await.status(), StatusCode::OK);
    let response = sign_out(&router, &signed, None).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(expires_cookies(&response), 2);
}
