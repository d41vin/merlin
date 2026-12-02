-- API-key metadata only. The raw secret lives in Windows Credential Manager;
-- SQLite stores a validated non-secret credential reference.
CREATE TABLE api_keys (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES resource_accounts(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(trim(label)) BETWEEN 1 AND 120),
    credential_reference TEXT NOT NULL UNIQUE CHECK (
        length(credential_reference) = 54
        AND credential_reference GLOB 'merlin:credential:*'
    ),
    masked_identifier TEXT CHECK (
        masked_identifier IS NULL OR length(trim(masked_identifier)) BETWEEN 1 AND 120
    ),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64),
    -- Unknown until a reliable use signal exists. Phase 4 never invents one.
    last_used_at TEXT CHECK (last_used_at IS NULL OR length(last_used_at) BETWEEN 1 AND 64),
    archived_at TEXT CHECK (archived_at IS NULL OR length(archived_at) BETWEEN 1 AND 64)
);

CREATE INDEX api_keys_resource_order_idx
    ON api_keys(resource_id, account_id, label COLLATE NOCASE, id);

CREATE INDEX api_keys_account_order_idx
    ON api_keys(account_id, label COLLATE NOCASE, id);

CREATE TRIGGER api_keys_account_resource_insert
BEFORE INSERT ON api_keys
BEGIN
    SELECT RAISE(ABORT, 'API key account must belong to the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM resource_accounts
        WHERE id = NEW.account_id AND resource_id = NEW.resource_id
    );
END;

CREATE TRIGGER api_keys_account_resource_update
BEFORE UPDATE OF account_id, resource_id ON api_keys
BEGIN
    SELECT RAISE(ABORT, 'API key account must belong to the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM resource_accounts
        WHERE id = NEW.account_id AND resource_id = NEW.resource_id
    );
END;

-- Extend the append-only history stream with credential metadata events.
-- Events stay content-free: no label, hint, reference, or secret is recorded.
CREATE TABLE resource_history_events_next (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'resource_created',
        'resource_updated',
        'resource_claimed',
        'reference_added',
        'reference_removed',
        'account_created',
        'account_updated',
        'account_status_changed',
        'allowance_created',
        'allowance_updated',
        'allowance_status_changed',
        'usage_recorded',
        'allowance_verified',
        'credential_created',
        'credential_updated',
        'credential_archived'
    )),
    summary TEXT NOT NULL CHECK (length(trim(summary)) BETWEEN 1 AND 200),
    metadata_json TEXT NOT NULL DEFAULT '{}' CHECK (
        json_valid(metadata_json) AND json_type(metadata_json) = 'object'
    ),
    occurred_at TEXT NOT NULL CHECK (length(occurred_at) BETWEEN 1 AND 64)
);

INSERT INTO resource_history_events_next (
    id, resource_id, event_type, summary, metadata_json, occurred_at
)
SELECT id, resource_id, event_type, summary, metadata_json, occurred_at
FROM resource_history_events;

DROP TABLE resource_history_events;

ALTER TABLE resource_history_events_next RENAME TO resource_history_events;

CREATE INDEX resource_history_events_resource_order_idx
    ON resource_history_events(resource_id, occurred_at, id);

-- Events are append-only. Deletion is reserved for the explicit resource purge path in P4-M7.
CREATE TRIGGER resource_history_events_no_update
BEFORE UPDATE ON resource_history_events
BEGIN
    SELECT RAISE(ABORT, 'resource history events are append-only');
END;
