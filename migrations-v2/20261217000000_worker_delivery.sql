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
-- A session can also be closed outright, which no later change reopens: when
-- the grant loses `library:deliver`, so that the grant given back while the
-- cleanup has not yet run does not revive it, and when its commit refuses the
-- file, so that a file that would not go is not offered again.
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
    -- When the session was closed: no call finds it again, and the cleanup
    -- deletes its file. Its size still counts against the library's quota
    -- until then, since the file still takes the disk.
    closed_at INTEGER,
    created_at INTEGER NOT NULL
) STRICT;

-- One open session per file and attempt: a worker re-offering a file it was
-- sending is given its session back, never a second one. A closed session
-- does not count, so the file can be sent again from the start.
CREATE UNIQUE INDEX worker_upload_session_attempt_hash
    ON worker_upload_session (attempt_id, declared_hash) WHERE closed_at IS NULL;

-- The ceiling and the cleanup read a job's sessions.
CREATE INDEX worker_upload_session_job ON worker_upload_session (job_id);
