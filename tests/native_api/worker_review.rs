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

#[tokio::test]
async fn approving_a_job_with_an_edition_another_fetches_merges_their_requests() {
    let fx = jobs_fixture().await;
    // A asks for the album without an edition, and C does too: one job.
    let a_job = fx.asked(group(1)).await;
    let (c_id, c) = user_token(&fx.state, "jobs-both").await;
    add_member(&fx.state, fx.library, c_id, "listener").await;
    let c_on_a = fx
        .ask(&c, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(c_on_a["job"]["id"], a_job.as_str());
    // B asks for edition 1 of it, a job of its own, and C asks for it too:
    // C stands on both jobs.
    let b = fx
        .ask(&fx.owner, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let b_job = b["job"]["id"].as_str().unwrap().to_owned();
    let c_on_b = fx
        .ask(&c, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(c_on_b["job"]["id"], b_job.as_str());

    let into = fx
        .decide(
            &a_job,
            "approve",
            Some(serde_json::json!({"release": edition(release(1))})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    // B's job was pending too: the approval queued it with this edition.
    assert_eq!(into["id"], b_job.as_str());
    assert_eq!(into["state"], "queued");
    assert_eq!(
        into["payload"]["release"]["release_mbid"],
        release(1).to_string()
    );
    let standing: Vec<&str> = into["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|request| request["username"].as_str().unwrap())
        .collect();
    assert_eq!(standing, ["jobs-listener", "jobs-owner", "jobs-both"]);

    let merged = fx.job(&a_job).await;
    assert_eq!(merged["state"], "merged");
    assert_eq!(merged["merged_into"], b_job.as_str());
    assert!(merged["requests"].as_array().unwrap().is_empty());
    assert_eq!(merged["withdrawn_requests"], 1);
    let last = merged["events"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["kind"], "merged");
    assert_eq!(last["details"]["moved"], 1);
    assert_eq!(last["details"]["already_there"], 1);

    // A follows the album through their own request, same id as before.
    let mine = fx.mine(&fx.listener).await;
    assert_eq!(mine[0]["job"]["id"], b_job.as_str());
    assert_eq!(mine[0]["job"]["state"], "queued");
    // Approving the merged job again has nothing to approve.
    fx.decide(
        &a_job,
        "approve",
        Some(serde_json::json!({"release": edition(release(1))})),
    )
    .await
    .assert_status(StatusCode::CONFLICT)
    .await;
}

#[tokio::test]
async fn a_merge_leaves_a_running_job_as_it_runs() {
    let fx = jobs_fixture().await;
    let running = fx.queued(1).await;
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
    let attempt = claimed["jobs"][0]["attempt_id"].clone();
    let before = fx.job(&running).await;
    // Two editions of group 1 live, so the owner's request waits on its own.
    fx.ask(&fx.owner, group(1), Some(release(7)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let waiting = fx
        .ask(&fx.owner, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let waiting = waiting["job"]["id"].as_str().unwrap().to_owned();
    let into = fx
        .decide(
            &waiting,
            "approve",
            Some(serde_json::json!({"release": edition(release(1))})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(into["id"], running.as_str());
    assert_eq!(into["state"], "claimed");
    assert_eq!(into["attempts"], before["attempts"]);
    assert_eq!(into["payload"], before["payload"]);
    // Not approved a second time: its trail gains the merge, nothing else.
    let kinds: Vec<String> = fx.job(&running).await["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(kinds.iter().filter(|kind| *kind == "approved").count(), 1);
    assert_eq!(kinds.last().unwrap(), "requests_merged");
    // The worker's attempt is untouched.
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{running}/heartbeat"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "phase": "downloading"})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
}

#[tokio::test]
async fn a_merge_across_two_groups_is_refused() {
    let fx = jobs_fixture().await;
    // Edition 1 asked under group 2, then the album of group 1 approved with
    // edition 1: one of the two named the wrong group.
    fx.ask(&fx.owner, group(2), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let waiting = fx.asked(group(1)).await;
    fx.decide(
        &waiting,
        "approve",
        Some(serde_json::json!({"release": edition(release(1))})),
    )
    .await
    .assert_status(StatusCode::CONFLICT)
    .await;
    assert_eq!(fx.job(&waiting).await["state"], "pending");
}

#[tokio::test]
async fn the_sweeper_resumes_leases_before_its_first_sweep() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    send_json(
        &fx.router,
        "POST",
        "/api/v2/worker/jobs/claim",
        &fx.worker_token,
        Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 0})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // As the server finds it on boot after a long stop.
    sqlx::query("UPDATE worker_job SET lease_expires_at = ? WHERE id = ?")
        .bind(now_ms() - 600_000)
        .bind(&job)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    // What `serve` awaits before it binds: the leases are resumed when it
    // returns, and the first sweep, which runs at once, finds nothing lapsed.
    fx.state.services.spawn_worker_job_sweeper().await;
    let lease: i64 = sqlx::query_scalar("SELECT lease_expires_at FROM worker_job WHERE id = ?")
        .bind(&job)
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    assert!(lease > now_ms());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let held = fx.job(&job).await;
    assert_eq!(held["state"], "claimed");
    assert_eq!(held["attempts"], 1);
}

#[tokio::test]
async fn no_sweep_runs_while_the_leases_cannot_be_resumed() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    send_json(
        &fx.router,
        "POST",
        "/api/v2/worker/jobs/claim",
        &fx.worker_token,
        Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 0})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    sqlx::query("UPDATE worker_job SET lease_expires_at = ? WHERE id = ?")
        .bind(now_ms() - 600_000)
        .bind(&job)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    // Extending a lease fails; ending an attempt, which clears it, does not:
    // only the resume is refused, and the sweep could still requeue.
    sqlx::query(
        "CREATE TRIGGER refuse_resume BEFORE UPDATE OF lease_expires_at ON worker_job \
         WHEN NEW.lease_expires_at > OLD.lease_expires_at \
         BEGIN SELECT RAISE(ABORT, 'resume refused'); END",
    )
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    fx.state.services.spawn_worker_job_sweeper().await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    // The worker's own call waits too: 503, and nothing judged.
    let attempt = fx.job(&job).await["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["kind"] == "claimed")
        .unwrap()["attempt_id"]
        .clone();
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{job}/heartbeat"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "phase": "downloading"})),
    )
    .await
    .assert_status(StatusCode::SERVICE_UNAVAILABLE)
    .await;
    let held = fx.job(&job).await;
    assert_eq!(held["state"], "claimed");
    assert_eq!(held["attempts"], 1);
}
