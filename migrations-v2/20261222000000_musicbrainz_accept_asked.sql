-- Accepting every confident album of a library at once (RFC-032 decision 10).
--
-- Each is looked up again before anything is written, one request every 1.1
-- seconds, so a library of a thousand albums takes twenty minutes: far longer
-- than a request may. Who asked is written here, and the background pass
-- applies the albums one after another, across a restart if it comes to that.
--
-- Both are NULL unless an album waits for its turn. `accept_asked_by` is an
-- account id without a foreign key, as `decided_by` is.
ALTER TABLE musicbrainz_album_decision ADD COLUMN accept_asked_by TEXT;
ALTER TABLE musicbrainz_album_decision ADD COLUMN accept_asked_at INTEGER;
