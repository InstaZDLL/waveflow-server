-- A received file whose track was deleted, and whose file is still to be
-- removed (RFC-036 decision 8).
--
-- SQLite and the disk share no transaction. The track goes first, in the
-- transaction that writes this row; the file goes after, and the row with
-- it. What is left between the two, by a disk that refuses or a server that
-- stops, is this row: it is what remembers that the file under that name is
-- to go, and what keeps a scan from making a track of it again.
--
-- The root is the library's as it was when the deletion was asked. A
-- relative path is never resolved under a root it was not recorded for: a
-- library moved since leaves its record with nothing to remove.
CREATE TABLE managed_file_removal (
    library_id TEXT NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    root_path TEXT NOT NULL,
    -- Drawn at random for each record. A path can be recorded again, once
    -- the same bytes have been received and deleted again: a pass that read
    -- the first record must not decide on the second, and a date does not
    -- tell them apart on a clock that went back.
    generation TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (library_id, relative_path)
) STRICT;
