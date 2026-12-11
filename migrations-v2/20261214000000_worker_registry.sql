-- The registry of external workers (RFC-033 decision 2): programs an operator
-- runs beside the server, which only ever call it. A worker is not an
-- account: it holds a credential of its own, stored as a SHA-256 hash like
-- every other, and registering it grants nothing over a library or an
-- account.
CREATE TABLE worker (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 64),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 500),
    token_hash BLOB NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    -- How many jobs it may hold at once (RFC-033 decision 5).
    max_jobs INTEGER NOT NULL DEFAULT 4 CHECK (max_jobs BETWEEN 1 AND 64),
    disabled INTEGER NOT NULL DEFAULT 0 CHECK (disabled IN (0, 1)),
    -- What its last `hello` said (RFC-033 decision 9): the protocol agreed,
    -- the software it runs, and the capabilities it declared that this server
    -- recognises. Empty until it has said hello once.
    protocol TEXT,
    software_name TEXT,
    software_version TEXT,
    capabilities_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(capabilities_json)),
    created_by TEXT REFERENCES account(id) ON DELETE SET NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    token_issued_at INTEGER NOT NULL,
    last_seen_at INTEGER
) STRICT;

CREATE UNIQUE INDEX worker_name_idx ON worker (lower(trim(name)));
