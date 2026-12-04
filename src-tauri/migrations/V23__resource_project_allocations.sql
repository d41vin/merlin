-- Resource-project allocation is a join record, not measured consumption. It
-- never changes allowances, usage, readiness, credentials, or project activity
-- beyond the single factual allocation event. Uniqueness makes the same pair
-- idempotent.
CREATE TABLE resource_project_allocations (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    allocated_at TEXT NOT NULL CHECK (length(allocated_at) BETWEEN 1 AND 64),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 10000),
    UNIQUE (resource_id, project_id)
);

CREATE INDEX resource_project_allocations_project_idx
    ON resource_project_allocations(project_id, resource_id);

CREATE INDEX resource_project_allocations_resource_idx
    ON resource_project_allocations(resource_id, project_id);

-- Extend the append-only resource history stream with the allocation removal
-- event. There is deliberately no project activity event type for removal.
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
        'credential_archived',
        'model_created',
        'model_updated',
        'model_active_changed',
        'model_association_added',
        'model_association_updated',
        'model_association_removed',
        'resource_unallocated'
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
