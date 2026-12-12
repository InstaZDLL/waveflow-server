-- The work external workers do (RFC-033 decisions 3 to 5): what a library
-- grants each worker, what it lets happen to a new job, the jobs themselves,
-- the requests behind them and the trail each job leaves.

-- What a library's owner or manager lets one worker do there (decision 3).
-- A capability is in force only when the worker declared it in its last
-- `hello`, this row grants it, and the worker is still enabled: every worker
-- route checks all three. No row is no grant.
CREATE TABLE library_worker_grant (
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    worker_id TEXT NOT NULL REFERENCES worker(id) ON DELETE CASCADE,
    capabilities_json TEXT NOT NULL CHECK (json_valid(capabilities_json)),
    granted_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    granted_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (library_id, worker_id)
) STRICT;

CREATE INDEX library_worker_grant_worker ON library_worker_grant(worker_id);

-- What happens to a new job of one kind in one library (decision 4): `off`,
-- the kind cannot be asked for; `manual`, an owner or a manager approves each
-- job; `auto`, queued at once. No row is `off`. `auto` is offered once files
-- can be delivered; the column already allows it so offering it changes no
-- schema.
CREATE TABLE library_job_policy (
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    policy TEXT NOT NULL CHECK (policy IN ('off', 'manual', 'auto')),
    updated_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (library_id, kind)
) STRICT;

-- One piece of work (decision 4). `subject` is what makes two jobs one:
-- `release:<mbid>` once an edition is chosen, `release-group:<mbid>` while it
-- waits for one; at most one live job per kind, library and subject.
CREATE TABLE worker_job (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    subject TEXT NOT NULL,
    release_group_mbid TEXT,
    release_mbid TEXT,
    -- What the worker reads, frozen when the job is approved: for a release,
    -- the edition and a copy of its tracklist. NULL until then.
    payload_json TEXT CHECK (payload_json IS NULL OR json_valid(payload_json)),
    state TEXT NOT NULL CHECK (state IN (
        'pending', 'queued', 'claimed', 'delivering', 'publishing',
        'succeeded', 'not_found', 'failed', 'refused', 'cancelled', 'expired',
        'merged'
    )),
    -- The attempt in progress (decision 5): who holds it, under which
    -- identifier, until when. Every heartbeat and report names the attempt.
    worker_id TEXT REFERENCES worker(id) ON DELETE SET NULL,
    attempt_id TEXT,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    attempt_started_at INTEGER,
    -- When a worker first claimed it, kept through every requeue: from then
    -- on the job runs for the library, and a member withdrawing the last
    -- request no longer cancels it. `attempts` cannot say this, since an
    -- attempt the worker did not lose is given back.
    first_claimed_at INTEGER,
    lease_expires_at INTEGER,
    progress_phase TEXT,
    progress_bytes INTEGER,
    progress_total INTEGER,
    -- How the job ended, as a worker reported it or the server decided it.
    error_code TEXT,
    error_detail TEXT CHECK (error_detail IS NULL OR length(error_detail) <= 1000),
    -- The report that ended it, so the same report repeated by a worker that
    -- lost the answer gets the same answer back.
    reported_attempt_id TEXT,
    report_json TEXT CHECK (report_json IS NULL OR json_valid(report_json)),
    decided_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    decided_at INTEGER,
    queued_at INTEGER,
    finished_at INTEGER,
    -- A job that named no edition, approved with one another live job
    -- already fetches, ends `merged`: its standing requests move to that
    -- job, named here, and follow it from then on.
    merged_into TEXT REFERENCES worker_job(id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX worker_job_live_subject ON worker_job(kind, library_id, subject)
    WHERE state IN ('pending', 'queued', 'claimed', 'delivering', 'publishing');
CREATE INDEX worker_job_queue ON worker_job(state, queued_at, id);
CREATE INDEX worker_job_worker ON worker_job(worker_id) WHERE worker_id IS NOT NULL;
CREATE INDEX worker_job_library ON worker_job(library_id, created_at);

-- What a member asked for (decision 4): two members asking for one record
-- make two requests on one job, and each follows the job through its own.
-- A member withdraws a request, never the job.
CREATE TABLE worker_request (
    id TEXT PRIMARY KEY NOT NULL,
    job_id TEXT NOT NULL REFERENCES worker_job(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    release_group_mbid TEXT,
    release_mbid TEXT,
    -- What the member was looking at, for the review and their own list.
    -- Shown escaped; nothing is decided on it.
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    artist TEXT NOT NULL CHECK (length(artist) BETWEEN 1 AND 200),
    note TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 500),
    created_at INTEGER NOT NULL,
    withdrawn_at INTEGER
) STRICT;

CREATE INDEX worker_request_job ON worker_request(job_id);
CREATE INDEX worker_request_user ON worker_request(user_id, created_at);

-- Every transition of a job, with who caused it: an account, a worker, or the
-- server itself when both are NULL (a lease that ran out).
CREATE TABLE worker_job_event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id TEXT NOT NULL REFERENCES worker_job(id) ON DELETE CASCADE,
    occurred_at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    actor_user_id TEXT REFERENCES account(id) ON DELETE SET NULL,
    worker_id TEXT REFERENCES worker(id) ON DELETE SET NULL,
    attempt_id TEXT,
    details_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(details_json))
) STRICT;

CREATE INDEX worker_job_event_job ON worker_job_event(job_id, id);
