-- RFC-033 decision 6, second half: the manifest a job's `succeeded` report is
-- accepted with, and the publication that follows it.
--
-- One row per file of the manifest, written in the transaction that moves the
-- job to `publishing`. A file the attempt staged names its session, the name
-- it is staged under and the final path it will take, relative to the
-- library's root; a file the library already held names only its track.
--
-- While the job is `publishing`, the final paths of its rows are reserved: the
-- scan writes no track at one of them, so a file renamed there before the
-- publication's transaction appears only with it. Leaving `publishing`
-- releases them, with no further write. The rows stay as the job's record of
-- what it delivered, and the track each file became is written on its row by
-- the same transaction that creates the tracks.
CREATE TABLE worker_publication_file (
    job_id TEXT NOT NULL REFERENCES worker_job(id) ON DELETE CASCADE,
    -- The MusicBrainz track of the frozen edition this file is.
    track_mbid TEXT NOT NULL,
    -- Order of the manifest, which is the order of the publication.
    position INTEGER NOT NULL CHECK (position >= 0),
    -- A staged file: its session, where it is staged and where it goes. NULL
    -- for a file the library already held.
    session_id TEXT,
    staged_path TEXT,
    relative_path TEXT,
    -- The bytes accepted: the staged file's, or those the held track had when
    -- the manifest was accepted, which the publication checks again.
    full_hash TEXT NOT NULL CHECK (length(full_hash) = 64),
    -- Set once the publication itself moved the file to its final path, never
    -- when it found the same bytes already there: abandoning a publication
    -- deletes only the files it moved.
    renamed INTEGER NOT NULL DEFAULT 0 CHECK (renamed IN (0, 1)),
    -- The track the file is: the one the library held, or the one the
    -- publication made. Not a reference: removing the track later is a
    -- manager's ordinary action, and the record of the job stays.
    track_id TEXT,
    CHECK ((session_id IS NULL) = (relative_path IS NULL)
       AND (session_id IS NULL) = (staged_path IS NULL)),
    CHECK (session_id IS NOT NULL OR track_id IS NOT NULL),
    PRIMARY KEY (job_id, track_mbid)
) STRICT;

-- The scan asks, for a library, which final paths are reserved.
CREATE INDEX worker_publication_file_path ON worker_publication_file (relative_path)
    WHERE relative_path IS NOT NULL;

-- A publication that cannot go on stays `publishing` and says why: one of
-- `final_path_taken`, `file_missing`, `unreadable`, `file_changed`,
-- `disk_error` or `server_error`. It is tried again at boot, or when an owner
-- or a manager asks; NULL while it runs.
ALTER TABLE worker_job ADD COLUMN publication_blocked TEXT;
ALTER TABLE worker_job ADD COLUMN publication_blocked_at INTEGER;
