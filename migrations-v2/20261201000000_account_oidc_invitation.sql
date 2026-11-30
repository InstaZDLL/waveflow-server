-- An administrator's invitation to link an account to the provider (RFC-031
-- decision 5).
--
-- Whoever opens the address it gives signs in at the provider, and the
-- identity that comes back is linked to this account. It is the way that needs
-- no identifier from the provider, and the one for an account whose owner
-- cannot sign in with a password.
--
-- One per account: issuing a new one replaces the previous, which then opens
-- nothing. Only the SHA-256 of the invitation is kept, as for every other
-- credential here, and the row is deleted by the redemption that spends it.
CREATE TABLE account_oidc_invitation (
    user_id TEXT PRIMARY KEY REFERENCES account(id) ON DELETE CASCADE,
    token_hash BLOB NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    issued_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;
