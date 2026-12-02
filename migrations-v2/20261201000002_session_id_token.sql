-- The ID token of a web session the identity provider opened, kept for one
-- use: naming that session to the provider when the person signs out, so the
-- provider ends its own session too (RFC-031 decision 13). Written only while
-- WAVEFLOW_OIDC_END_SESSION is on.
--
-- Encrypted under the instance key, as the Subsonic password is: the token
-- carries the person's claims, and the provider needs it whole, so a hash
-- would not do. It goes with its session in every way a session ends: the
-- cascade when the session row is deleted, the trigger below when it is
-- revoked (a sign-out, an administrator, the provider-only boot, an account
-- disabled), and a sweep at boot and every hour for the ones that merely
-- expired.
CREATE TABLE session_id_token (
    session_id TEXT PRIMARY KEY NOT NULL REFERENCES session(id) ON DELETE CASCADE,
    nonce BLOB NOT NULL CHECK (length(nonce) = 12),
    ciphertext BLOB NOT NULL CHECK (length(ciphertext) > 16),
    created_at INTEGER NOT NULL
) STRICT;

CREATE TRIGGER session_id_token_revoked
AFTER UPDATE OF revoked_at ON session
WHEN NEW.revoked_at IS NOT NULL
BEGIN
    DELETE FROM session_id_token WHERE session_id = NEW.id;
END;
