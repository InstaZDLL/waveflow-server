-- Completing the library from MusicBrainz (RFC-032): the library's consent,
-- and where the decisions, the matches and what they filled are kept
-- (decisions 2, 6 and 8).
--
-- Nothing reads or writes these tables yet: the first step of the RFC lays
-- them down with the client, and the pass that fills them is the next one's.
--
-- Every table is per library and goes with the album, track or artist it is
-- about; nothing is instance-wide. The same album in two libraries is two
-- albums to this schema, so it is two decisions. Each row names its library
-- beside its subject and the foreign key holds the pair, as `track` does with
-- its album: a row can never claim a library its subject is not in.
--
-- `decided_by` is an account id without a foreign key, as
-- `artist_credit_decision.decided_by` is: an account removed later does not
-- take the library's decision with it. NULL is the pass deciding on its own.

-- Whether a library's titles may be sent to MusicBrainz (decision 2). The
-- operator's `WAVEFLOW_MUSICBRAINZ` allows the feature on the instance; this
-- is the owner's call for the one library, turned on by an owner or a
-- manager. Off by default, and off through an upgrade: no library is enrolled
-- by a migration.
ALTER TABLE library ADD COLUMN enrich INTEGER NOT NULL DEFAULT 0 CHECK (enrich IN (0, 1));

-- One decision per album (decisions 4 and 5).
--
-- `signature` hashes exactly what the matcher read when the album was
-- compared: a result is written only while the album still has it, and an
-- album whose signature moved is looked at again. `release_*` is what the
-- review shows of the release, kept so the review asks nothing; a `no_match`
-- has none. `named_by_files` says the files carried this release's
-- identifier, which skips the search and changes what confident means.
-- `cover_state` is the Cover Art Archive's part (decision 7): `wanted` while
-- the release has a cover this album lacks and none was fetched, `fetched`,
-- or `none` when the release has none; NULL when no cover is asked for.
-- `pending_reason` says why an album once applied or confident waits again.
CREATE TABLE musicbrainz_album_decision (
    album_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    state TEXT NOT NULL
        CHECK (state IN ('applied', 'confident', 'pending', 'rejected', 'no_match')),
    signature TEXT NOT NULL CHECK (length(signature) = 64),
    release_id TEXT CHECK (release_id IS NULL OR length(release_id) = 36),
    release_group_id TEXT CHECK (release_group_id IS NULL OR length(release_group_id) = 36),
    score REAL CHECK (score IS NULL OR (score >= 0 AND score <= 1)),
    release_title TEXT,
    release_credit TEXT,
    release_track_count INTEGER CHECK (release_track_count IS NULL OR release_track_count >= 0),
    release_date TEXT,
    release_country TEXT,
    release_genres_json TEXT
        CHECK (release_genres_json IS NULL OR json_type(release_genres_json) = 'array'),
    named_by_files INTEGER NOT NULL DEFAULT 0 CHECK (named_by_files IN (0, 1)),
    cover_state TEXT CHECK (cover_state IS NULL OR cover_state IN ('wanted', 'fetched', 'none')),
    pending_reason TEXT,
    compared_at INTEGER NOT NULL,
    decided_by TEXT,
    decided_at INTEGER,
    updated_at INTEGER NOT NULL,
    -- A decision that matched names its release; one that matched nothing
    -- names none. A rejection may be either.
    CHECK (state NOT IN ('applied', 'confident', 'pending') OR release_id IS NOT NULL),
    CHECK (state <> 'no_match' OR release_id IS NULL),
    -- What a track's match names, so the match is held to the same library.
    UNIQUE (album_id, library_id),
    FOREIGN KEY (album_id, library_id) REFERENCES album(id, library_id) ON DELETE CASCADE
) STRICT;

-- The review pages a library's decisions, most recent first, by state.
CREATE INDEX musicbrainz_album_decision_library
    ON musicbrainz_album_decision(library_id, state, updated_at DESC);
-- A pass asks again about the `no_match` ones older than thirty days.
CREATE INDEX musicbrainz_album_decision_compared
    ON musicbrainz_album_decision(state, compared_at);

-- The recording paired with each track of a matched album, and how well.
-- Held by the album's decision: forgetting the decision forgets its pairs.
-- Both keys are pairs with the library, so a track of one library cannot be
-- matched under another library's decision.
CREATE TABLE musicbrainz_track_match (
    track_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    album_id TEXT NOT NULL,
    recording_id TEXT NOT NULL CHECK (length(recording_id) = 36),
    score REAL NOT NULL CHECK (score >= 0 AND score <= 1),
    FOREIGN KEY (track_id, library_id) REFERENCES track(id, library_id) ON DELETE CASCADE,
    FOREIGN KEY (album_id, library_id)
        REFERENCES musicbrainz_album_decision(album_id, library_id) ON DELETE CASCADE
) STRICT;

CREATE INDEX musicbrainz_track_match_album ON musicbrainz_track_match(album_id);

-- What a match filled on an album, kept as a fallback whatever shows
-- (decision 6). Each value sits beside whether it is the one in the
-- catalogue column, which it is exactly when the files had nothing there: a
-- tag always takes the column and clears the mark, and Undo empties only the
-- columns whose mark is set. A mark is never set without its value.
CREATE TABLE musicbrainz_album_fill (
    album_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    year INTEGER,
    year_in_catalog INTEGER NOT NULL DEFAULT 0 CHECK (year_in_catalog IN (0, 1)),
    original_release_date TEXT,
    original_release_date_in_catalog INTEGER NOT NULL DEFAULT 0
        CHECK (original_release_date_in_catalog IN (0, 1)),
    artwork_hash TEXT REFERENCES artwork(hash) ON DELETE SET NULL,
    artwork_in_catalog INTEGER NOT NULL DEFAULT 0 CHECK (artwork_in_catalog IN (0, 1)),
    updated_at INTEGER NOT NULL,
    CHECK (year IS NOT NULL OR year_in_catalog = 0),
    CHECK (original_release_date IS NOT NULL OR original_release_date_in_catalog = 0),
    CHECK (artwork_hash IS NOT NULL OR artwork_in_catalog = 0),
    FOREIGN KEY (album_id, library_id) REFERENCES album(id, library_id) ON DELETE CASCADE
) STRICT;

-- Every image the artwork sweep removes is looked up here, by the foreign key
-- and by the trigger below, under the writer gate: indexed, as the other
-- tables naming an image are.
CREATE INDEX musicbrainz_album_fill_artwork ON musicbrainz_album_fill(artwork_hash);

-- A cover the artwork sweep removes takes its mark with it. The foreign key
-- empties `artwork_hash`, and the check above would then refuse the deletion
-- while the mark was still set; clearing the mark first lets the sweep go
-- through. The sweep only removes an image nothing in the catalogue names,
-- so a set mark here was already stale.
CREATE TRIGGER musicbrainz_album_fill_artwork_removed BEFORE DELETE ON artwork
BEGIN
    UPDATE musicbrainz_album_fill SET artwork_in_catalog = 0
    WHERE artwork_hash = OLD.hash AND artwork_in_catalog = 1;
END;

-- The same for a track: its year and its genres, which a scan of a changed
-- file rewrites from its tags and, where the tags have none, from here.
CREATE TABLE musicbrainz_track_fill (
    track_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    year INTEGER,
    year_in_catalog INTEGER NOT NULL DEFAULT 0 CHECK (year_in_catalog IN (0, 1)),
    genres_json TEXT CHECK (genres_json IS NULL OR json_type(genres_json) = 'array'),
    genres_in_catalog INTEGER NOT NULL DEFAULT 0 CHECK (genres_in_catalog IN (0, 1)),
    updated_at INTEGER NOT NULL,
    CHECK (year IS NOT NULL OR year_in_catalog = 0),
    CHECK (genres_json IS NOT NULL OR genres_in_catalog = 0),
    FOREIGN KEY (track_id, library_id) REFERENCES track(id, library_id) ON DELETE CASCADE
) STRICT;

-- A matched recording's credits, as names (decision 6). Never in
-- `track_credit`, which the scan owns and rewrites from the file; and no
-- `artist` row is made for a credited name. `detail` is the instrument or
-- vocal part, empty when the role has none. Positions are per role.
CREATE TABLE musicbrainz_track_credit (
    track_id TEXT NOT NULL,
    library_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (length(role) > 0),
    position INTEGER NOT NULL CHECK (position >= 0),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    detail TEXT NOT NULL DEFAULT '',
    artist_mbid TEXT CHECK (artist_mbid IS NULL OR length(artist_mbid) = 36),
    PRIMARY KEY (track_id, role, position),
    FOREIGN KEY (track_id, library_id) REFERENCES track(id, library_id) ON DELETE CASCADE
) STRICT;

-- One decision per artist (decision 5). An artist is never applied on its
-- own: the best candidate waits as `pending` with the facts the review
-- shows, until someone accepts or rejects it. `album_evidence` counts the
-- confident albums crediting it under exactly its local name, zero for a
-- candidate a name search found alone.
CREATE TABLE musicbrainz_artist_decision (
    artist_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending', 'accepted', 'rejected')),
    artist_mbid TEXT NOT NULL CHECK (length(artist_mbid) = 36),
    name TEXT NOT NULL,
    disambiguation TEXT,
    kind TEXT,
    country TEXT,
    area TEXT,
    begin_date TEXT,
    end_date TEXT,
    genres_json TEXT CHECK (genres_json IS NULL OR json_type(genres_json) = 'array'),
    score REAL NOT NULL CHECK (score >= 0 AND score <= 1),
    album_evidence INTEGER NOT NULL DEFAULT 0 CHECK (album_evidence >= 0),
    compared_at INTEGER NOT NULL,
    decided_by TEXT,
    decided_at INTEGER,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (artist_id, library_id) REFERENCES artist(id, library_id) ON DELETE CASCADE
) STRICT;

CREATE INDEX musicbrainz_artist_decision_library
    ON musicbrainz_artist_decision(library_id, state, updated_at DESC);
