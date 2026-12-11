-- Which API token a credential descends from, so that revoking the token ends
-- what it authorized.
--
-- A token could pair a device through the native consent, and mint another
-- token, and the credentials it made that way carried its scopes and, since
-- the previous migration, its deadline. Revoking it reached none of them: the
-- device paired from it went on refreshing, and the token it minted went on
-- working, because nothing recorded where either came from. Revocation is the
-- third thing a credential hands on, after its scopes and its deadline.
--
-- The column names the nearest API token above the row: for a token or a
-- session made by a request that arrived on a token, that token; for one made
-- by a session a token authorized, the token that session names. A row a
-- person's own session made names none. Revoking a token revokes the tokens
-- that name it, in turn, and every session and unspent code naming any of
-- them.
--
-- NULL for every row written before this migration: nothing recorded which
-- token authorized an older session or minted an older token, so the lineage
-- cannot be recovered for it.
--
-- SET NULL rather than CASCADE on delete: a token is deleted only with its
-- account, and an administrator's token may have minted one for another
-- account, which must not vanish with it.
ALTER TABLE api_token ADD COLUMN authorizing_token_id TEXT
    REFERENCES api_token(id) ON DELETE SET NULL;
ALTER TABLE session ADD COLUMN authorizing_token_id TEXT
    REFERENCES api_token(id) ON DELETE SET NULL;
ALTER TABLE oauth_authorization ADD COLUMN authorizing_token_id TEXT
    REFERENCES api_token(id) ON DELETE SET NULL;

CREATE INDEX api_token_lineage_idx ON api_token(authorizing_token_id)
    WHERE authorizing_token_id IS NOT NULL;
CREATE INDEX session_lineage_idx ON session(authorizing_token_id)
    WHERE authorizing_token_id IS NOT NULL;
CREATE INDEX oauth_authorization_lineage_idx ON oauth_authorization(authorizing_token_id)
    WHERE authorizing_token_id IS NOT NULL;
