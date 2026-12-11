-- Which folder on disk a filed folder was made to mirror (#496).
--
-- Filing by disk folders creates a filed folder for each folder the unfiled
-- tracks sit in on disk, and files them there. Run again, it must find the
-- folders it made rather than make them a second time, and two disk folders
-- whose names collide among siblings, `Twice` and `twice`, must keep the
-- filed folder each was given, `Twice` and `twice (2)`, whatever order the
-- next run meets them in. A name cannot say which disk folder it mirrors, so
-- this row does.
--
-- `disk_path` is the folder's path below the library root as the scanner
-- records it in `track.relative_path`, separated by `/` and compared exactly.
-- The filed folder stays the owner's: renamed or moved, it keeps the row, and
-- the next run still files that disk folder's new tracks into it. Deleted, it
-- takes the row with it, and the next run makes it again.
CREATE TABLE library_folder_disk_source (
    folder_id TEXT PRIMARY KEY,
    library_id TEXT NOT NULL,
    disk_path TEXT NOT NULL,
    FOREIGN KEY (folder_id, library_id)
        REFERENCES library_folder(id, library_id) ON DELETE CASCADE,
    UNIQUE (library_id, disk_path)
) STRICT;
