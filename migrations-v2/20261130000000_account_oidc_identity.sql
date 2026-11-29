-- Which provider identity an account is (RFC-031 decision 4).
--
-- An identity is the pair (issuer, `sub`) and nothing else: OpenID Connect
-- promises that `sub` is unique and never reassigned within an issuer, and no
-- other claim does. A username, a display name or an email address can be
-- edited by its owner, reused after an account is deleted, or shared between
-- providers, so matching on any of them would hand an account to whoever next
-- carried the value.
--
-- One identity per account per issuer, one account per identity. The issuer is
-- stored exactly as the discovery document confirmed it, so changing
-- `WAVEFLOW_OIDC_ISSUER` matches no existing link: a different issuer is a
-- different set of people.
CREATE TABLE account_oidc_identity (
    issuer TEXT NOT NULL CHECK (length(issuer) > 0),
    subject TEXT NOT NULL CHECK (length(subject) BETWEEN 1 AND 255),
    user_id TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    last_sign_in_at INTEGER,
    PRIMARY KEY (issuer, subject),
    UNIQUE (user_id, issuer)
) STRICT;
