//! What a library's owner reviews and what outlives a member (RFC-033,
//! step 2): an approval long enough for a box set, a job's standing requests,
//! and the jobs an account deleted had kept alive. Over the fixture of
//! `worker_jobs`.

use super::worker_jobs::*;
use super::*;

/// An edition of `count` tracks, each titled with `title_chars` characters
/// that serialize as escaped surrogate pairs, the longest a title encodes.
fn long_edition(count: usize, title_chars: usize) -> serde_json::Value {
    let title: String = "\u{1F3B5}".repeat(title_chars);
    let tracks: Vec<_> = (1..=count)
        .map(|n| {
            serde_json::json!({
                "recording_mbid": uuid::Uuid::from_u128(0x5000 + n as u128),
                "disc": 1 + (n - 1) / 999,
                "position": 1 + (n - 1) % 999,
                "title": title,
                "length_ms": 200_000,
            })
        })
        .collect();
    serde_json::json!({
        "release_mbid": release(1),
        "title": "Box Set",
        "artist": "Fixture Artist",
        "tracks": tracks,
    })
}

/// The edition serialized as `serde_json` would, with every non-ASCII
/// character escaped, the largest form a client may send.
fn escaped(body: &serde_json::Value) -> String {
    let plain = serde_json::to_string(body).unwrap();
    let mut out = String::with_capacity(plain.len() * 6);
    for c in plain.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04X}"));
            }
        }
    }
    out
}

async fn post_raw(fx: &Jobs, uri: &str, body: String) -> axum::response::Response {
    fx.router
        .clone()
        .oneshot(
            Request::post(uri)
                .header("authorization", format!("Bearer {}", fx.owner))
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn an_approval_carries_a_full_box_set_and_no_more() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let approve = format!("/api/v2/libraries/{}/jobs/{job}/approve", fx.library);

    // Past the tracks allowed: refused for what it says, not for its size.
    let too_many = escaped(&serde_json::json!({"release": long_edition(501, 1)}));
    post_raw(&fx, &approve, too_many)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;

    // Five hundred tracks of the longest titles, every character escaped:
    // far past the server-wide 16 KiB, and accepted.
    let full = escaped(&serde_json::json!({"release": long_edition(500, 300)}));
    assert!(full.len() > 16 * 1024);
    let approved = post_raw(&fx, &approve, full)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(
        approved["payload"]["release"]["tracks"]
            .as_array()
            .unwrap()
            .len(),
        500
    );
}

#[tokio::test]
async fn a_job_lists_its_standing_requests_and_counts_the_withdrawn() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let owner_request = fx
        .ask(&fx.owner, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // The owner asks and withdraws, again and again, while the listener's
    // request keeps the job alive.
    let mut withdrawn = vec![owner_request];
    for _ in 0..3 {
        send_json(
            &fx.router,
            "DELETE",
            &format!("/api/v2/requests/{}", withdrawn.last().unwrap()),
            &fx.owner,
            None,
        )
        .await
        .assert_status(StatusCode::NO_CONTENT)
        .await;
        let again = fx
            .ask(&fx.owner, group(1), None)
            .await
            .assert_status(StatusCode::CREATED)
            .await;
        withdrawn.push(again["id"].as_str().unwrap().to_owned());
    }
    let summary = fx.job(&job).await;
    let standing: Vec<&str> = summary["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|request| request["username"].as_str().unwrap())
        .collect();
    assert_eq!(standing, ["jobs-listener", "jobs-owner"]);
    assert_eq!(summary["withdrawn_requests"], 3);
}

async fn delete_account(fx: &Jobs, username: &str) {
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/admin/users/{username}"),
        &fx.admin_session,
        None,
    )
    .await
    .assert_status(StatusCode::NO_CONTENT)
    .await;
}

#[tokio::test]
async fn deleting_an_account_abandons_the_jobs_only_it_kept_alive() {
    let fx = jobs_fixture().await;
    // Only the listener asked: the job goes with the account.
    let alone = fx.asked(group(1)).await;
    // The owner asked too: the job stays for them.
    let shared = fx.asked(group(2)).await;
    fx.ask(&fx.owner, group(2), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    // A worker took it once: it runs on for the library.
    let started = fx.queued(3).await;
    let claimed = send_json(
        &fx.router,
        "POST",
        "/api/v2/worker/jobs/claim",
        &fx.worker_token,
        Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 0})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(claimed["jobs"][0]["job_id"], started.as_str());

    delete_account(&fx, "jobs-listener").await;

    let ended = fx.job(&alone).await;
    assert_eq!(ended["state"], "cancelled");
    let last = ended["events"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["kind"], "abandoned");
    assert_eq!(fx.job(&shared).await["state"], "pending");
    assert_eq!(fx.job(&started).await["state"], "claimed");
}
