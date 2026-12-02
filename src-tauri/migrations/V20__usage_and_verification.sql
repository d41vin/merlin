-- Explicit verification provenance. Null means no explicit verification has been
-- recorded; 'user' means the current last_verified_at came from the explicit
-- verification action. No provider check exists in Phase 4.
ALTER TABLE allowances ADD COLUMN verification_source TEXT
    CHECK (verification_source IS NULL OR verification_source = 'user');

CREATE TABLE usage_records (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    allowance_id TEXT NOT NULL REFERENCES allowances(id) ON DELETE CASCADE,
    amount TEXT NOT NULL CHECK (
        length(amount) BETWEEN 1 AND 40
        AND amount GLOB '[0-9]*'
        AND amount NOT GLOB '*[^0-9.]*'
        AND substr(amount, -1) <> '.'
        AND length(amount) - length(replace(amount, '.', '')) <= 1
    ),
    unit TEXT NOT NULL CHECK (length(trim(unit)) BETWEEN 1 AND 40),
    stated_remaining_amount TEXT CHECK (
        stated_remaining_amount IS NULL OR (
            length(stated_remaining_amount) BETWEEN 1 AND 40
            AND stated_remaining_amount GLOB '[0-9]*'
            AND stated_remaining_amount NOT GLOB '*[^0-9.]*'
            AND substr(stated_remaining_amount, -1) <> '.'
            AND length(stated_remaining_amount) - length(replace(stated_remaining_amount, '.', '')) <= 1
        )
    ),
    recorded_at TEXT NOT NULL CHECK (length(recorded_at) BETWEEN 1 AND 64),
    source TEXT NOT NULL CHECK (source IN ('manual', 'imported')),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 10000),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64)
);

CREATE INDEX usage_records_resource_order_idx
    ON usage_records(resource_id, recorded_at, id);

CREATE INDEX usage_records_allowance_order_idx
    ON usage_records(allowance_id, recorded_at, id);

CREATE TRIGGER usage_records_allowance_unit_insert
BEFORE INSERT ON usage_records
BEGIN
    SELECT RAISE(ABORT, 'usage must reference an allowance on the same resource with the same unit')
    WHERE NOT EXISTS (
        SELECT 1 FROM allowances
        WHERE id = NEW.allowance_id
            AND resource_id = NEW.resource_id
            AND lower(trim(unit)) = lower(trim(NEW.unit))
    );
END;

-- Usage records are append-only. Deletion is reserved for the explicit resource
-- purge path in P4-M7.
CREATE TRIGGER usage_records_no_update
BEFORE UPDATE ON usage_records
BEGIN
    SELECT RAISE(ABORT, 'usage records are append-only');
END;

-- Extend the append-only history stream with usage and verification events.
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
        'allowance_verified'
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
