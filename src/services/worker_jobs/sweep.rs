//! What ends an attempt when no worker call does (RFC-033 decision 5): a
//! lease that ran out puts its job back in the queue, or ends it `expired`
//! after its third attempt; an attempt past its limit fails `timed_out`.
//!
//! A worker's next call would find the same and end the attempt itself; the
//! sweep is for the worker that never calls again.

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
    /// Starts the sweep: once now, then every fifteen seconds.
    pub fn spawn_worker_job_sweeper(&self) {
        let services = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(SWEEP_INTERVAL);
            loop {
                ticker.tick().await;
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
        if !lapsed.is_empty() {
            self.wake_claims();
        }
        Ok(JobSweep {
            requeued_or_expired: lapsed.len(),
            timed_out: overdue.len(),
        })
    }
}
