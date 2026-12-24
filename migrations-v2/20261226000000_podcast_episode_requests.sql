-- Podcast episodes downloaded for an account that is not a manager (RFC-035).
--
-- An episode remembers who asked for its download and **as what**: `manager`
-- or `listener`, what the account was when it asked, written once and never
-- worked out again from its role. `requested_by` goes to `NULL` with its
-- account, so the account alone could not carry the counts: an episode whose
-- account is gone still counts against the listeners' share, and a promotion
-- or a demotion moves no episode from one count to the other.
--
-- `download_id` names **one attempt**. A copy can now be given back while its
-- download runs and asked for again by somebody else; the write that ends a
-- download names its attempt, so an old one cannot record its file under the
-- new one's account.
--
-- The three are written together when a download is queued and cleared
-- together when the episode goes back to `new` or is deleted.
ALTER TABLE podcast_episode ADD COLUMN requested_by TEXT
    REFERENCES account(id) ON DELETE SET NULL;

ALTER TABLE podcast_episode ADD COLUMN requested_as TEXT
    CHECK (requested_as IN ('manager', 'listener'));

ALTER TABLE podcast_episode ADD COLUMN download_id TEXT;

-- Every episode stored or failed before this was asked for by a manager:
-- nobody else could.
UPDATE podcast_episode SET requested_as='manager'
 WHERE status IN ('completed', 'downloading', 'error');

-- What a listener's request counts: its own stored and waiting episodes, and
-- every listener's.
CREATE INDEX podcast_episode_requested_idx
    ON podcast_episode (requested_as, requested_by)
    WHERE requested_as IS NOT NULL;
