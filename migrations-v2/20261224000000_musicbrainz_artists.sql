-- The artists of an enrolled library, compared with MusicBrainz (RFC-032,
-- step 6, decision 5).
--
-- The artist a release credits, when it credits exactly one and under the
-- name the album's own artist has here. It is what an artist's proposal is
-- drawn from before any search by name, and what the review counts as the
-- albums that vouch for it. NULL on every decision already there: the release
-- was not kept, and those albums vouch for nobody until they are compared
-- again.
--
-- `release_artist_for` is the library's artist that name was held against,
-- the one the album's row pointed at then. A credit split files the album
-- under another artist without the album being compared again, and what a
-- release said of `Alpha & Beta` says nothing of `Alpha`: the evidence counts
-- for the artist it was established for and for no other.
ALTER TABLE musicbrainz_album_decision
    ADD COLUMN release_artist_id TEXT
    CHECK (release_artist_id IS NULL OR length(release_artist_id) = 36);
ALTER TABLE musicbrainz_album_decision
    ADD COLUMN release_artist_for TEXT;

-- `musicbrainz_artist_decision` could not say "searched, and nothing found":
-- its state was one of three and its artist was required, so an artist with no
-- candidate would have been searched for again at every pass. A check cannot
-- be changed in place, so the table is built again. Nothing has written it
-- since it was laid down; what a database holds of it is carried over all the
-- same.
--
-- `no_match` names no artist and is asked about again after thirty days, as an
-- album is. `named_by_files` says the files carried the artist's identifier,
-- which is read and never searched for. `looked_up` says the facts are those
-- of the artist's own record, and not the few a search answers with: only
-- such a row can be accepted without asking MusicBrainz again. `files_id` is
-- the identifier the artist's row carried when it was compared, as the row had
-- it: a scan that gives the artist another one leaves a waiting proposal where
-- it is, and what was proposed for the files as they were is not accepted for
-- the files as they are.
CREATE TABLE musicbrainz_artist_decision_rebuilt (
    artist_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending', 'accepted', 'rejected', 'no_match')),
    artist_mbid TEXT CHECK (artist_mbid IS NULL OR length(artist_mbid) = 36),
    name TEXT,
    disambiguation TEXT,
    kind TEXT,
    country TEXT,
    area TEXT,
    begin_date TEXT,
    end_date TEXT,
    genres_json TEXT CHECK (genres_json IS NULL OR json_type(genres_json) = 'array'),
    score REAL CHECK (score IS NULL OR (score >= 0 AND score <= 1)),
    album_evidence INTEGER NOT NULL DEFAULT 0 CHECK (album_evidence >= 0),
    named_by_files INTEGER NOT NULL DEFAULT 0 CHECK (named_by_files IN (0, 1)),
    looked_up INTEGER NOT NULL DEFAULT 0 CHECK (looked_up IN (0, 1)),
    files_id TEXT,
    compared_at INTEGER NOT NULL,
    decided_by TEXT,
    decided_at INTEGER,
    updated_at INTEGER NOT NULL,
    -- A decision about a candidate names it; one that found none names none.
    CHECK (state = 'no_match' OR (artist_mbid IS NOT NULL AND name IS NOT NULL AND score IS NOT NULL)),
    CHECK (state <> 'no_match' OR artist_mbid IS NULL),
    FOREIGN KEY (artist_id, library_id) REFERENCES artist(id, library_id) ON DELETE CASCADE
) STRICT;

INSERT INTO musicbrainz_artist_decision_rebuilt
    (artist_id, library_id, state, artist_mbid, name, disambiguation, kind, country, area,
     begin_date, end_date, genres_json, score, album_evidence, compared_at, decided_by,
     decided_at, updated_at)
SELECT artist_id, library_id, state, artist_mbid, name, disambiguation, kind, country, area,
       begin_date, end_date, genres_json, score, album_evidence, compared_at, decided_by,
       decided_at, updated_at
  FROM musicbrainz_artist_decision;

DROP TABLE musicbrainz_artist_decision;
ALTER TABLE musicbrainz_artist_decision_rebuilt RENAME TO musicbrainz_artist_decision;

-- The review pages a library's decisions, most recent first, by state.
CREATE INDEX musicbrainz_artist_decision_library
    ON musicbrainz_artist_decision(library_id, state, updated_at DESC);
-- A pass asks again about the `no_match` ones older than thirty days.
CREATE INDEX musicbrainz_artist_decision_compared
    ON musicbrainz_artist_decision(state, compared_at);
