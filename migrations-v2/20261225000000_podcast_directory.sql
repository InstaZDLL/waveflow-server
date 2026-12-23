-- The podcast directory (RFC-034): a channel may be subscribed from the
-- directory, by any account.
--
-- `directory_id` is the directory's own id for the show, written when a
-- channel is subscribed from the directory or recognised as one of its shows
-- afterwards. Unique where it is set, so two accounts subscribing to the same
-- show at once cannot both store it: the second is answered the first's
-- channel. It is what lets a chart, which names no feed, say which of its
-- shows are followed.
ALTER TABLE podcast_channel ADD COLUMN directory_id INTEGER;

CREATE UNIQUE INDEX podcast_channel_directory_id
    ON podcast_channel (directory_id)
    WHERE directory_id IS NOT NULL;

-- How the channel came: added by a manager, or by an account that was not one
-- when it subscribed. Written once and never worked out again from the
-- account's role, because `created_by` goes to NULL when its account is
-- deleted and a role changes: the share of the list such accounts may hold
-- together is counted on this column, so neither moves a channel from one
-- side to the other. Every channel that exists was added by a manager.
ALTER TABLE podcast_channel ADD COLUMN added_by TEXT NOT NULL DEFAULT 'manager'
    CHECK (added_by IN ('manager', 'account'));
