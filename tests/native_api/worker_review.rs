//! What a library's owner reviews and what outlives a member (RFC-033,
//! steps 2 and 3): an edition long enough for a box set, read from
//! MusicBrainz and checked against the group asked for, a job's standing
//! requests, and the jobs an account deleted had kept alive. Over the fixture
//! of `worker_jobs`.

use super::worker_catalogue::{release_json, Reply};
use super::worker_jobs::*;
use super::*;

/// An edition of `count` tracks in group 1, each titled with `title_chars`
/// characters.
fn long_edition(count: usize, title_chars: usize) -> serde_json::Value {
    let title: String = "\u{1F3B5}".repeat(title_chars);
    let tracks: Vec<_> = (1..=count as u128)
        .map(|n| {
            (
                uuid::Uuid::from_u128(0x7000 + n),
                uuid::Uuid::from_u128(0x5000 + n),
                title.clone(),
            )
        })
        .collect();
    release_json(release(1), group(1), &tracks)
}

#[tokio::test]
async fn an_approval_freezes_a_full_box_set_and_no_more() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;

    // MusicBrainz lists more tracks than a job may carry: refused.
    fx.catalogue
        .set(release(1), Reply::Release(long_edition(501, 1)));
    fx.decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;

    // Five hundred tracks with titles past the longest a job keeps: frozen,
    // the titles cut rather than the approval refused.
    fx.catalogue
        .set(release(1), Reply::Release(long_edition(500, 400)));
    let approved = fx
        .decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::OK)
        .await;
    let tracks = approved["payload"]["release"]["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 500);
    assert_eq!(tracks[499]["title"].as_str().unwrap().chars().count(), 300);
}

#[tokio::test]
async fn an_edition_of_another_group_is_refused_and_the_job_waits() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    // Release 2 is, for MusicBrainz, an edition of group 2.
    let refused = fx
        .decide(&job, "approve", Some(approval(release(2))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    assert_eq!(refused["code"], "edition_not_in_group");
    // An edition MusicBrainz does not know is no edition of anything.
    fx.catalogue.set(release(1), Reply::Status(404));
    fx.decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    // MusicBrainz out of reach: the approval waits until it can be asked.
    fx.catalogue.set(release(1), Reply::Status(500));
    let unreached = fx
        .decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::SERVICE_UNAVAILABLE)
        .await;
    assert_eq!(unreached["code"], "musicbrainz_unavailable");
    let detail = fx.job(&job).await;
    assert_eq!(detail["state"], "pending");
    assert!(detail["payload"].is_null());
}

#[tokio::test]
async fn musicbrainz_is_asked_only_for_a_decision_the_caller_may_make() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let before = fx.catalogue.asked();
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/libraries/{}/jobs/{job}/approve", fx.library),
        &fx.listener,
        Some(approval(release(1))),
    )
    .await
    .assert_status(StatusCode::NOT_FOUND)
    .await;
    // A request naming an edition, approved with another: refused before
    // anything is sent.
    let by_edition = fx
        .ask(&fx.listener, group(3), Some(release(3)))
        .await
        .assert_status(StatusCode::CREATED)
        .await["job"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    fx.decide(&by_edition, "approve", Some(approval(release(4))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    assert_eq!(fx.catalogue.asked(), before);
    // Named by the request, the edition needs no naming at approval.
    let approved = fx
        .decide(&by_edition, "approve", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(approved["release_mbid"], release(3).to_string());
    assert_eq!(fx.catalogue.asked(), before + 1);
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

/// Dates jobs ahead of the clock, which is what a job is to a writer that
/// read the clock before a write that went ahead of it, or in the same
/// millisecond as it.
async fn date_ahead(fx: &Jobs, jobs: &[&String]) -> i64 {
    let dated = now_ms() + 60_000;
    for job in jobs {
        sqlx::query("UPDATE worker_job SET updated_at = ? WHERE id = ?")
            .bind(dated)
            .bind(job.as_str())
            .execute(fx.state.db.pool())
            .await
            .unwrap();
    }
    dated
}

#[tokio::test]
async fn a_decision_and_a_claim_date_a_job_past_the_date_it_had() {
    let fx = jobs_fixture().await;
    let refused = fx.asked(group(1)).await;
    let queued = fx.queued(2).await;
    let dated = date_ahead(&fx, &[&refused, &queued]).await;

    let ended = fx
        .decide(&refused, "refuse", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(ended["state"], "refused");
    assert!(ended["updated_at"].as_i64().unwrap() > dated);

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
    assert_eq!(claimed["jobs"][0]["job_id"], queued.as_str());
    assert!(fx.job(&queued).await["updated_at"].as_i64().unwrap() > dated);
}

/// The two transitions above are tried; the others are held to the same
/// rule by their text, so a write added later cannot date a job plainly.
#[test]
fn every_statement_that_writes_a_job_dates_it_forward() {
    fn sources(directory: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut writes = 0;
    let mut undated = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices("UPDATE worker_job SET") {
            writes += 1;
            let statement = &text[at..];
            let set = &statement[..statement.find("WHERE").unwrap_or(statement.len())];
            if !set.contains("updated_at = MAX(updated_at + 1, ?") {
                let line = text[..at].matches('\n').count() + 1;
                undated.push(format!("{}:{line}", file.display()));
            }
        }
    }
    // Twenty when this was written; fewer means the search no longer finds
    // them, not that there are none.
    assert!(writes >= 20, "only {writes} writes of a job were found");
    assert!(undated.is_empty(), "written without its date: {undated:?}");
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

    let dated = date_ahead(&fx, &[&shared, &alone]).await;
    delete_account(&fx, "jobs-listener").await;

    let ended = fx.job(&alone).await;
    assert_eq!(ended["state"], "cancelled");
    // Cancelled after it was dated again: its date did not go back.
    assert!(ended["updated_at"].as_i64().unwrap() > dated);
    let last = ended["events"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["kind"], "abandoned");
    // The job two had asked for stays, with one of them, and is dated again:
    // who asked changed, and a reader tells its later reading by that date.
    let kept = fx.job(&shared).await;
    assert_eq!(kept["state"], "pending");
    assert_eq!(kept["requests"].as_array().unwrap().len(), 1);
    assert_eq!(kept["requests"][0]["username"], "jobs-owner");
    assert!(kept["updated_at"].as_i64().unwrap() > dated);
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
        .decide(&a_job, "approve", Some(approval(release(1))))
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
    fx.decide(&a_job, "approve", Some(approval(release(1))))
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
        .decide(&waiting, "approve", Some(approval(release(1))))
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
    fx.decide(&waiting, "approve", Some(approval(release(1))))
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

/// A grant is replaced whole. A manager who changes one capability sends the
/// others back as they read them, so a write built on an old reading says
/// what it read, and is refused without writing when that is no longer the
/// grant: what another manager took away meanwhile is not handed back.
#[tokio::test]
async fn a_grant_built_on_an_old_reading_is_refused_and_writes_nothing() {
    let fx = jobs_fixture().await;
    let path = format!("/api/v2/libraries/{}/workers/{}", fx.library, fx.worker);
    let put = |capabilities: serde_json::Value, expected: serde_json::Value| {
        send_json(
            &fx.router,
            "PUT",
            &path,
            &fx.owner,
            Some(serde_json::json!({"capabilities": capabilities, "expected": expected})),
        )
    };
    let granted = || async {
        send_json(&fx.router, "GET", &path, &fx.owner, None)
            .await
            .assert_status(StatusCode::OK)
            .await["granted"]
            .clone()
    };

    // What the library's audit trail says of its workers' grants.
    let audited = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM audit_event \
             WHERE subject_id = ? AND kind LIKE 'library.worker_%'",
        )
        .bind(fx.library.to_string())
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap()
    };

    // The worker is granted one kind of job. A write that read something
    // else is refused, and one that read that is taken.
    fx.grant(&fx.owner, &["job:acquire.release"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(granted().await, serde_json::json!(["job:acquire.release"]));
    let before = audited().await;
    let refused = put(
        serde_json::json!(["library:deliver", "job:acquire.release"]),
        serde_json::json!(["catalog:read"]),
    )
    .await
    .assert_status(StatusCode::PRECONDITION_FAILED)
    .await;
    assert_eq!(refused["code"], "worker_grant_moved");
    assert_eq!(granted().await, serde_json::json!(["job:acquire.release"]));
    // Nor is a grant recorded that was not made; the one taken is.
    assert_eq!(audited().await, before);
    put(
        serde_json::json!(["library:deliver", "job:acquire.release"]),
        serde_json::json!(["job:acquire.release"]),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(audited().await, before + 1);

    // One manager takes `library:deliver` away, having read both: the
    // reading is told as a set, in whatever order and however often.
    let narrowed = put(
        serde_json::json!(["job:acquire.release"]),
        serde_json::json!(["library:deliver", "job:acquire.release", "library:deliver"]),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        narrowed["granted"],
        serde_json::json!(["job:acquire.release"])
    );

    // Another, who had read both too, adds `catalog:read` to what they
    // read: refused, and `library:deliver` stays taken away.
    put(
        serde_json::json!(["catalog:read", "job:acquire.release", "library:deliver"]),
        serde_json::json!(["job:acquire.release", "library:deliver"]),
    )
    .await
    .assert_status(StatusCode::PRECONDITION_FAILED)
    .await;
    assert_eq!(granted().await, serde_json::json!(["job:acquire.release"]));

    // Read again, the same change lands on the grant as it stands.
    put(
        serde_json::json!(["catalog:read", "job:acquire.release"]),
        serde_json::json!(["job:acquire.release"]),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        granted().await,
        serde_json::json!(["catalog:read", "job:acquire.release"])
    );

    // Withdrawing everything is a write like another: an old reading is
    // refused, and the grant stays.
    put(
        serde_json::json!([]),
        serde_json::json!(["job:acquire.release"]),
    )
    .await
    .assert_status(StatusCode::PRECONDITION_FAILED)
    .await;
    assert_eq!(
        granted().await,
        serde_json::json!(["catalog:read", "job:acquire.release"])
    );

    // Withdrawn, there is no grant left: that reads as the grant of
    // nothing, and is expected as such.
    put(
        serde_json::json!([]),
        serde_json::json!(["catalog:read", "job:acquire.release"]),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    put(
        serde_json::json!(["catalog:read"]),
        serde_json::json!(["job:acquire.release"]),
    )
    .await
    .assert_status(StatusCode::PRECONDITION_FAILED)
    .await;
    assert_eq!(granted().await, serde_json::json!([]));
    put(serde_json::json!(["catalog:read"]), serde_json::json!([]))
        .await
        .assert_status(StatusCode::OK)
        .await;

    // A caller that says nothing of what it read replaces the grant as
    // before.
    fx.grant(&fx.owner, &["library:deliver"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(granted().await, serde_json::json!(["library:deliver"]));
    // And so does one that sends no reading by name.
    send_json(
        &fx.router,
        "PUT",
        &path,
        &fx.owner,
        Some(serde_json::json!({"capabilities": ["catalog:read"], "expected": null})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(granted().await, serde_json::json!(["catalog:read"]));

    // Two managers who read the same grant and write at once: the reading
    // is compared in the transaction that writes, so one of them is taken
    // and the other refused, whichever comes first.
    put(
        serde_json::json!(["job:acquire.release", "library:deliver"]),
        serde_json::json!(["catalog:read"]),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let read = serde_json::json!(["job:acquire.release", "library:deliver"]);
    let before = audited().await;
    let (one, other) = tokio::join!(
        put(serde_json::json!(["library:deliver"]), read.clone()),
        put(serde_json::json!(["job:acquire.release"]), read.clone()),
    );
    let mut answers = [one.status(), other.status()];
    answers.sort();
    assert_eq!(answers, [StatusCode::OK, StatusCode::PRECONDITION_FAILED]);
    // The grant is the one of the write that was taken, and it alone is
    // recorded.
    let taken = if one.status() == StatusCode::OK {
        serde_json::json!(["library:deliver"])
    } else {
        serde_json::json!(["job:acquire.release"])
    };
    assert_eq!(granted().await, taken);
    assert_eq!(audited().await, before + 1);
    put(serde_json::json!(["catalog:read"]), granted().await)
        .await
        .assert_status(StatusCode::OK)
        .await;

    // Whether a reading is still the grant is told to a steward of the
    // library and about a worker that exists, and to nobody else: a listener
    // and an unknown worker hear 404 whatever they say they read.
    for expected in [serde_json::json!(["catalog:read"]), serde_json::json!([])] {
        let body = serde_json::json!({"capabilities": ["audio:read"], "expected": expected});
        send_json(&fx.router, "PUT", &path, &fx.listener, Some(body.clone()))
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
        let nobody = format!(
            "/api/v2/libraries/{}/workers/{}",
            fx.library,
            uuid::Uuid::from_u128(0xdead)
        );
        send_json(&fx.router, "PUT", &nobody, &fx.owner, Some(body))
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
    }
    assert_eq!(granted().await, serde_json::json!(["catalog:read"]));
}
