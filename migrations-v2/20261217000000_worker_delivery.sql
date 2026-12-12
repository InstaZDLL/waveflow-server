-- RFC-033 decision 6, first half: the files a worker's attempt hands over.
--
-- A session belongs to one attempt of one job. It is RFC-008's
-- `upload_session` with the member replaced by the attempt: the hash and size
-- announced before the bytes, the fragments received so far, and, once its
-- file is complete and checked, when it was staged. The file itself lives in
-- the library's working area, under `.waveflow-managed/.delivery/`, named by
-- the session and keeping its extension; no walk enters that folder.
--
-- A session is over when its attempt is no longer the job's, the job has
-- left `claimed` and `delivering`, or the library no longer grants the worker
-- `library:deliver`: every call checks that first, so nothing acts on it from
-- then, and the cleanup deletes its file and then its row.
-- The row stays while the file will not go, which is why nothing here
-- cascades from the attempt: the row is what remembers the file.
CREATE TABLE worker_upload_session (
    id TEXT PRIMARY KEY NOT NULL,
    -- Gone with its job only when the library goes, as RFC-008's sessions go.
    job_id TEXT NOT NULL REFERENCES worker_job(id) ON DELETE CASCADE,
    attempt_id TEXT NOT NULL,
    -- The worker the session answers, and no other. Not a reference: a worker
    -- deleted leaves its sessions for the cleanup, which deletes their files
    -- before their rows.
    worker_id TEXT NOT NULL,
    declared_hash TEXT NOT NULL CHECK (length(declared_hash) = 64),
    declared_size INTEGER NOT NULL CHECK (declared_size > 0),
    extension TEXT NOT NULL,
    received_bytes INTEGER NOT NULL DEFAULT 0
        CHECK (received_bytes >= 0 AND received_bytes <= declared_size),
    next_chunk INTEGER NOT NULL DEFAULT 0 CHECK (next_chunk >= 0),
    -- When the commit staged the file: only a complete one is.
    staged_at INTEGER CHECK (staged_at IS NULL OR received_bytes = declared_size),
    created_at INTEGER NOT NULL
) STRICT;

-- One session per file and attempt: a worker re-offering a file it was
-- sending is given its session back, never a second one.
CREATE UNIQUE INDEX worker_upload_session_attempt_hash
    ON worker_upload_session (attempt_id, declared_hash);

-- The ceiling and the cleanup read a job's sessions.
CREATE INDEX worker_upload_session_job ON worker_upload_session (job_id);
