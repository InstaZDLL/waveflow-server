-- RFC-036 decision 8: a manager's pin, the first rule of decision 5.
--
-- When the pin was made, NULL for a track nobody pinned. A pin is on a
-- track, not on a group: it holds for whatever group that track is in after
-- the groups are drawn again, and of two pinned tracks that end in one
-- group the pin made last wins. It is for the library, not per account, and
-- goes with the row when the track is purged.
--
-- Not a date to show: an order. Each pin is written later than every pin of
-- its library, so that two made in one millisecond, or one made after the
-- clock went back, are still ordered as they were made.
ALTER TABLE track ADD COLUMN version_pinned_at INTEGER;

-- The latest pin of a library, which the next one is written after.
CREATE INDEX track_pinned_idx ON track(library_id, version_pinned_at)
    WHERE version_pinned_at IS NOT NULL;
