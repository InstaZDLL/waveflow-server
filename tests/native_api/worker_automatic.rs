//! A library that approves its jobs on its own (RFC-033 decision 4): under
//! `auto`, a job naming its edition is queued once the server has read the
//! edition from MusicBrainz; one naming only a group waits for a person. Over
//! the fixture of `worker_jobs`.

use super::worker_catalogue::Reply;
use super::worker_jobs::*;
use super::*;

impl Jobs {
    async fn approve_automatically(&self) -> usize {
        self.state.services.approve_automatically().await.unwrap()
    }
}

#[tokio::test]
async fn auto_queues_a_job_that_names_its_edition() {
    let fx = jobs_fixture().await;
    fx.set_policy("auto").await;
    let asked = fx
        .ask(&fx.listener, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let job = asked["job"]["id"].as_str().unwrap().to_owned();
    fx.approve_automatically().await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "queued");
    assert_eq!(
        summary["payload"]["release"]["release_mbid"],
        release(1).to_string()
    );
    assert_eq!(
        summary["payload"]["release"]["tracks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // Nobody decided it: the server did, under the library's policy.
    assert!(summary["decided_at"].is_i64());
}

#[tokio::test]
async fn auto_leaves_a_group_without_an_edition_to_a_person() {
    let fx = jobs_fixture().await;
    fx.set_policy("auto").await;
    let job = fx.asked(group(1)).await;
    assert_eq!(fx.approve_automatically().await, 0);
    assert_eq!(fx.job(&job).await["state"], "pending");
}

#[tokio::test]
async fn auto_refuses_an_edition_that_cannot_be_fetched_for_the_request() {
    let fx = jobs_fixture().await;
    fx.set_policy("auto").await;
    // Filed under another group than the one asked for.
    let elsewhere = fx
        .ask(&fx.listener, group(1), Some(release(2)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    // Unknown to MusicBrainz.
    fx.catalogue.set(release(3), Reply::Status(404));
    let unknown = fx
        .ask(&fx.listener, group(3), Some(release(3)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(fx.approve_automatically().await, 0);
    let elsewhere = fx.job(elsewhere["job"]["id"].as_str().unwrap()).await;
    assert_eq!(elsewhere["state"], "refused");
    assert_eq!(elsewhere["error_code"], "edition_not_in_group");
    let unknown = fx.job(unknown["job"]["id"].as_str().unwrap()).await;
    assert_eq!(unknown["state"], "refused");
    assert_eq!(unknown["error_code"], "edition_unknown");
}

#[tokio::test]
async fn auto_waits_for_musicbrainz_and_for_the_policy() {
    let fx = jobs_fixture().await;
    fx.catalogue.set(release(1), Reply::Status(503));
    fx.set_policy("auto").await;
    let asked = fx
        .ask(&fx.listener, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let job = asked["job"]["id"].as_str().unwrap().to_owned();
    // MusicBrainz cannot answer: the job waits, and is tried again.
    assert_eq!(fx.approve_automatically().await, 0);
    assert_eq!(fx.job(&job).await["state"], "pending");
    // Back to `manual`, the library decides nothing on its own any more.
    fx.set_policy("manual").await;
    fx.catalogue.set(
        release(1),
        Reply::Release(super::worker_catalogue::release_json(
            release(1),
            group(1),
            &[(
                super::worker_catalogue::track(1),
                uuid::Uuid::from_u128(0x3001),
                "One".into(),
            )],
        )),
    );
    assert_eq!(fx.approve_automatically().await, 0);
    assert_eq!(fx.job(&job).await["state"], "pending");
    // Turned to `auto` again, the waiting job is queued.
    fx.set_policy("auto").await;
    fx.approve_automatically().await;
    assert_eq!(fx.job(&job).await["state"], "queued");
}

#[tokio::test]
async fn auto_passes_over_an_edition_musicbrainz_cannot_answer() {
    let fx = jobs_fixture().await;
    fx.set_policy("auto").await;
    // The oldest waiting edition gets no usable answer, now or later.
    fx.catalogue.set(release(1), Reply::Status(503));
    let stuck = fx
        .ask(&fx.listener, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    let next = fx
        .ask(&fx.listener, group(2), Some(release(2)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    // A request already set a pass going: how many this one queued says
    // nothing; the states do.
    fx.approve_automatically().await;
    assert_eq!(
        fx.job(stuck["job"]["id"].as_str().unwrap()).await["state"],
        "pending"
    );
    assert_eq!(
        fx.job(next["job"]["id"].as_str().unwrap()).await["state"],
        "queued"
    );
}

#[tokio::test]
async fn auto_reaches_past_several_editions_musicbrainz_cannot_answer() {
    let fx = jobs_fixture().await;
    fx.set_policy("auto").await;
    let mut stuck = Vec::new();
    for n in 1..=3 {
        fx.catalogue.set(release(n), Reply::Status(503));
        let asked = fx
            .ask(&fx.listener, group(n), Some(release(n)))
            .await
            .assert_status(StatusCode::CREATED)
            .await;
        stuck.push(asked["job"]["id"].as_str().unwrap().to_owned());
    }
    let next = fx
        .ask(&fx.listener, group(4), Some(release(4)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    // The first pass stops after three unanswered in a row; the next passes
    // over them.
    fx.approve_automatically().await;
    fx.approve_automatically().await;
    assert_eq!(
        fx.job(next["job"]["id"].as_str().unwrap()).await["state"],
        "queued"
    );
    for job in &stuck {
        assert_eq!(fx.job(job).await["state"], "pending");
    }
}
