-- RFC-036 decisions 4 to 6: one version stands for a track.
--
-- `version_of` names the preferred track of the group a track is in, and is
-- NULL on that preferred track and on a track with no other version.
-- `version_count` is the size of the group, one for a track alone. Both are
-- derived: the server draws them again whenever a set changes, and at boot
-- for every library, which is also what fills them after this migration (the
-- order of decision 5 reads the measurements of RFC-016 and is not written
-- twice, once here and once in the code).
--
-- A preferred track that is deleted leaves its versions with nobody to
-- point at until their set is drawn again, rather than keeping the delete
-- from happening.
ALTER TABLE track ADD COLUMN version_of TEXT REFERENCES track(id) ON DELETE SET NULL;
ALTER TABLE track ADD COLUMN version_count INTEGER NOT NULL DEFAULT 1 CHECK (version_count >= 1);

-- The delete above looks for the rows that point at the one going.
CREATE INDEX track_version_of_idx ON track(version_of) WHERE version_of IS NOT NULL;

-- A track that carries either field while being in no set is found without
-- reading the library.
CREATE INDEX track_versioned_idx ON track(library_id)
    WHERE version_of IS NOT NULL OR version_count <> 1;

-- An album's song count and duration now leave the other versions out
-- (decision 6): the index that answered them from itself has to hold the
-- column they test.
DROP INDEX IF EXISTS track_album_available_idx;
CREATE INDEX track_album_available_idx ON track(album_id, is_available, version_of, duration_ms);
