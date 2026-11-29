-- How each session began, and how each authorization code was consented to
-- (RFC-031 decision 7).
--
-- `password` and `oidc` are a person signing in; `delegated` is a session an
-- API token authorized through the native consent, which no person proved.
-- `legacy` is what this migration gives every row already here: the server
-- has long let an API token authorize a native session, and nothing recorded
-- which sessions began that way, so calling the old rows `password` would
-- call some delegated sessions interactive. A `legacy` session keeps its
-- rights and its expiry; it is simply never taken as proof that a person
-- signed in. Every row written from now on names its origin explicitly, so
-- the default only ever applies to the rows below.
ALTER TABLE session ADD COLUMN origin TEXT NOT NULL DEFAULT 'legacy'
    CHECK (origin IN ('password', 'oidc', 'delegated', 'legacy'));

ALTER TABLE oauth_authorization ADD COLUMN origin TEXT NOT NULL DEFAULT 'legacy'
    CHECK (origin IN ('password', 'oidc', 'delegated', 'legacy'));
