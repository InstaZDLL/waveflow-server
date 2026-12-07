-- Acquisition requests (RFC-032): a listener asks for a MusicBrainz release
-- group, an owner/manager or administrator approves it, and an operator's
-- worker downloads and imports it. The server owns the queue; the worker is
-- authenticated by a token of its own, never a user's bearer.
CREATE TABLE acquisition_request (
    id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    requested_by TEXT NOT NULL REFERENCES account(id) ON DELETE RESTRICT,
    decided_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    release_group_mbid TEXT,
    artist TEXT NOT NULL,
    title TEXT NOT NULL,
    year INTEGER,
    requested_quality TEXT NOT NULL
        CHECK (requested_quality IN ('source', 'flac', 'mp3-320', 'opus-160')),
    quality TEXT
        CHECK (quality IS NULL OR quality IN ('source', 'flac', 'mp3-320', 'opus-160')),
    status TEXT NOT NULL
        CHECK (status IN ('pending', 'approved', 'acquiring', 'importing',
                          'completed', 'not_found', 'failed', 'refused', 'cancelled')),
    error_code TEXT,
    error_detail TEXT,
    worker_id TEXT,
    provider_job_id TEXT,
    claimed_at INTEGER,
    lease_expires_at INTEGER,
    progress_bytes INTEGER,
    total_bytes INTEGER,
    scan_id TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    decided_at INTEGER,
    started_at INTEGER,
    completed_at INTEGER
) STRICT;

CREATE INDEX acquisition_request_library_status_idx
    ON acquisition_request (library_id, status, created_at);
CREATE INDEX acquisition_request_user_idx
    ON acquisition_request (requested_by, created_at);
CREATE UNIQUE INDEX acquisition_request_active_mbid_idx
    ON acquisition_request (library_id, release_group_mbid)
    WHERE release_group_mbid IS NOT NULL
      AND status IN ('pending', 'approved', 'acquiring', 'importing');

CREATE TABLE acquisition_event (
    id TEXT PRIMARY KEY NOT NULL,
    request_id TEXT NOT NULL REFERENCES acquisition_request(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    actor_id TEXT REFERENCES account(id) ON DELETE SET NULL,
    detail_json TEXT
) STRICT;

CREATE INDEX acquisition_event_request_idx
    ON acquisition_event (request_id, at);
