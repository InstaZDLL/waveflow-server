-- Finding an account's events of one kind without reading the whole history.
--
-- The accounts listing asks, for each account, whether the provider created
-- it (an `oidc.account_created` event naming it, RFC-031). The only index was
-- on time, so each of those questions read every event ever recorded, and the
-- history only grows.
CREATE INDEX audit_event_kind_subject_idx ON audit_event(kind, subject_id);
