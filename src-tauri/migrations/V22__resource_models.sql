-- Manually curated API models. This is not a live catalogue: no network fetch,
-- provider sync, scraping, or background refresh exists. Models are optional.
CREATE TABLE resource_models (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 10000),
    pricing_note TEXT NOT NULL DEFAULT '' CHECK (length(pricing_note) <= 10000),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64)
);

CREATE INDEX resource_models_resource_order_idx
    ON resource_models(resource_id, active DESC, name COLLATE NOCASE, id);

-- Descriptive model-to-project associations only. A row may say that a project
-- uses or prefers a model; it never records measured consumption, allocation,
-- allowance changes, readiness, or project activity.
CREATE TABLE resource_model_project_associations (
    id TEXT PRIMARY KEY,
    model_id TEXT NOT NULL REFERENCES resource_models(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    relationship TEXT NOT NULL CHECK (relationship IN ('uses', 'prefers')),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 10000),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64),
    UNIQUE (model_id, project_id)
);

CREATE INDEX resource_model_project_associations_project_idx
    ON resource_model_project_associations(project_id, model_id);

-- Extend the append-only history stream with manually curated model events.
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
        'model_association_removed'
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
