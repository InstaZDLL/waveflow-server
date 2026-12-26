-- Filing that follows the disk, and where a received track goes (RFC-036
-- decisions 2 and 3).
--
-- `library.file_from_disk`: while it is on, every scan that completes files
-- the library's unfiled tracks into filed folders that mirror their folders
-- on disk, the pass #496 added behind a button. On by default, existing
-- libraries included: an existing library is filed at its next scan, and no
-- track anybody filed is moved. A library whose owner sorts by hand turns it
-- off.
ALTER TABLE library ADD COLUMN file_from_disk INTEGER NOT NULL DEFAULT 1
    CHECK (file_from_disk IN (0, 1));

-- Which album artist, or which album of one, a filed folder was made for.
--
-- A file received from a client sits under `.waveflow-managed`, named by its
-- hash: it has no disk folder worth mirroring. Its album's filed tracks say
-- where it goes when they agree; when they do not, it goes to
-- `<album artist>/<album>` at the root of the filed tree, and a second track
-- of that album must find the folder the first one made rather than make
-- another. A name cannot say what a folder was made for (two album artists
-- whose names collide among siblings keep the folder each was given), so
-- this row does, as `library_folder_disk_source` does for a disk folder.
--
-- `album` is empty on the album artist's own folder. Both are the strings
-- the catalogue shows, compared exactly. The filed folder stays the owner's:
-- renamed or moved, it keeps the row; deleted, it takes the row with it and
-- the next track makes the folder again.
CREATE TABLE library_folder_tag_source (
    folder_id TEXT PRIMARY KEY,
    library_id TEXT NOT NULL,
    album_artist TEXT NOT NULL,
    album TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (folder_id, library_id)
        REFERENCES library_folder(id, library_id) ON DELETE CASCADE,
    UNIQUE (library_id, album_artist, album)
) STRICT;
