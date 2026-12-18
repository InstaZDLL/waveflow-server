-- Whether an applied album's credits were written (RFC-032, step 5).
--
-- `musicbrainz_track_credit` has existed since the tables were laid down, and
-- nothing wrote it: an album applied before this step has its dates and its
-- genres, and no credit. The release has to be read again to give them, one
-- request an album, so the background pass does it, and this says which
-- albums it has done.
--
-- 0 on every decision already there, which is what makes them due. Set when a
-- match is applied with `credits` among `WAVEFLOW_MUSICBRAINZ_FIELDS`, whether
-- or not the release credits anyone, and back to 0 whenever the decision is
-- written again.
ALTER TABLE musicbrainz_album_decision
    ADD COLUMN credits_settled INTEGER NOT NULL DEFAULT 0 CHECK (credits_settled IN (0, 1));

-- On how many of the album's tracks the release credits somebody, as it was
-- when the album was last compared: what the review says a match would give.
-- NULL on a decision compared before this, which says nothing either way.
ALTER TABLE musicbrainz_album_decision
    ADD COLUMN release_credited_tracks INTEGER
    CHECK (release_credited_tracks IS NULL OR release_credited_tracks >= 0);
