-- The deadline of the credential that consented to a native client, carried
-- from the consent to the session it is redeemed for.
--
-- An API token with an expiry could authorize a device through the native
-- consent, and the session redeemed from it was issued with deadlines of its
-- own, which every refresh pushed forward: a token that stopped working
-- tomorrow left behind a session that never did. The scope rule already held
-- across that hop; this is the same rule applied to time. A credential hands
-- on no more life than it has.
--
-- NULL for a consent given by a person, and for every row written before this
-- migration: nothing recorded which token authorized an older session, so the
-- deadline cannot be recovered for it.
ALTER TABLE oauth_authorization ADD COLUMN credential_expires_at INTEGER;
ALTER TABLE session ADD COLUMN credential_expires_at INTEGER;
