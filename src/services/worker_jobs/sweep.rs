//! What ends an attempt when no worker call does (RFC-033 decision 5): a
//! lease that ran out puts its job back in the queue, or ends it `expired`
//! after its third attempt; an attempt past its limit fails `timed_out`.
//!
//! A worker's next call would find the same and end the attempt itself; the
//! sweep is for the worker that never calls again. Each pass also clears the
//! files of attempts that are over (`delivery::cleanup`), publishes what waits
//! in `publishing` (`publication`) and approves the jobs of libraries that
//! approve on their own (`automatic`).

use super::*;
use crate::storage::database::worker_jobs::fail_timed_out;

/// How often the sweep looks.
const SWEEP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15);

/// What one sweep ended.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct JobSweep {
    pub requeued_or_expired: usize,
    pub timed_out: usize,
}

impl DomainServices {
    /// Starts the sweep, once the attempts the last run left are resumed:
    /// once now, then every fifteen seconds. Awaited before the server takes
    /// a call, so no worker's first heartbeat after a restart finds a lease
    /// the restart let run out.
    ///
    /// Should the resume fail, nothing is swept until it succeeds, retried at
    /// each tick: a sweep over leases the restart let run out would cost every
    /// job in flight an attempt, which is what the resume is there to spare.
    pub async fn spawn_worker_job_sweeper(&self) {
        let mut resumed = self.resume_once().await;
        // A publication the last run left, blocked ones included: RFC-033
        // tries them again at every boot. Nothing about leases is involved.
        self.spawn_publications(true);
        let services = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(SWEEP_INTERVAL);
            loop {
                ticker.tick().await;
                if !resumed {
                    resumed = services.resume_once().await;
                    if !resumed {
                        continue;
                    }
                }
                match services.sweep_worker_jobs(now_ms()).await {
                    Ok(swept) if swept == JobSweep::default() => {}
                    Ok(swept) => tracing::info!(
                        lapsed = swept.requeued_or_expired,
                        timed_out = swept.timed_out,
                        "worker jobs swept"
                    ),
                    Err(error) => tracing::warn!(%error, "could not sweep the worker jobs"),
                }
            }
        });
    }

    /// One try at resuming the leases, logged; whether it succeeded. The
    /// outcome is shared with the worker's calls, which wait on it.
    async fn resume_once(&self) -> bool {
        let resumed = match self.resume_worker_jobs(now_ms()).await {
            Ok(0) => true,
            Ok(resumed) => {
                tracing::info!(resumed, "worker job leases resumed after a restart");
                true
            }
            Err(error) => {
                tracing::warn!(%error, "could not resume the worker job leases; not sweeping yet");
                false
            }
        };
        self.leases_resumed
            .store(resumed, std::sync::atomic::Ordering::Release);
        resumed
    }

    /// Gives every attempt in progress a full lease from `now`. Run once at
    /// boot: while the server was down no worker could heartbeat, so a lease
    /// that ran out then says nothing about the worker, and counting it would
    /// cost every job in flight an attempt for each restart. The six-hour
    /// limit is left as it was, downtime included. Returns how many leases it
    /// extended.
    pub async fn resume_worker_jobs(&self, now: i64) -> Result<u64, ServiceError> {
        let lease = JOB_LEASE.as_millis() as i64;
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let resumed = sqlx::query(
            "UPDATE worker_job SET lease_expires_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE state IN ('claimed', 'delivering') \
               AND (lease_expires_at IS NULL OR lease_expires_at < ?)",
        )
        .bind(now + lease)
        .bind(now)
        .bind(now + lease)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        tx.commit().await?;
        Ok(resumed)
    }

    /// Ends what has run out by `now`. Public so a test can sweep at a time
    /// of its choosing rather than wait for the clock.
    pub async fn sweep_worker_jobs(&self, now: i64) -> Result<JobSweep, ServiceError> {
        let limit = JOB_ATTEMPT_LIMIT.as_millis() as i64;
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        // Whichever deadline came first decides, as on a worker's call: the
        // limit only for an attempt whose lease still held when it came.
        let overdue: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM worker_job \
             WHERE state IN ('claimed', 'delivering') AND attempt_started_at + ? <= ? \
               AND lease_expires_at > attempt_started_at + ?",
        )
        .bind(limit)
        .bind(now)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
        for job in &overdue {
            fail_timed_out(&mut tx, parse_id(job)?, now).await?;
        }
        let lapsed: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM worker_job \
             WHERE state IN ('claimed', 'delivering') AND lease_expires_at <= ? \
               AND lease_expires_at <= attempt_started_at + ?",
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await?;
        for job in &lapsed {
            end_attempt(&mut tx, parse_id(job)?, "lease_expired", true, now).await?;
        }
        tx.commit().await?;
        // Released before the cleanup, which takes the gate itself.
        drop(_writer);
        if !lapsed.is_empty() {
            self.wake_claims();
        }
        // The files of every attempt over, whatever ended it: this pass, a
        // call since, or a restart before the cleanup ran. In the background,
        // so a slow disk never holds up the next tick's leases.
        self.spawn_delivery_cleanup();
        // A publication a pass missed, and a MusicBrainz that could not be
        // reached for an approval: both are caught up here.
        self.spawn_publications(false);
        self.spawn_automatic_approvals();
        Ok(JobSweep {
            requeued_or_expired: lapsed.len(),
            timed_out: overdue.len(),
        })
    }
}
