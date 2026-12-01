CREATE TABLE resources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    name_normalized TEXT NOT NULL CHECK (length(trim(name_normalized)) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 10000),
    category TEXT NOT NULL CHECK (category IN ('ai_coding', 'llm_api', 'other_developer')),
    ownership_status TEXT NOT NULL CHECK (ownership_status IN ('potential', 'owned', 'archived')),
    product_info TEXT NOT NULL DEFAULT '' CHECK (length(product_info) <= 10000),
    source_url TEXT CHECK (source_url IS NULL OR length(source_url) BETWEEN 1 AND 4096),
    claimed_at TEXT,
    archived_at TEXT,
    archive_reason TEXT CHECK (archive_reason IS NULL OR length(archive_reason) <= 2000),
    status_before_archive TEXT
        CHECK (status_before_archive IS NULL OR status_before_archive IN ('potential', 'owned')),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64),
    CHECK (ownership_status <> 'potential' OR claimed_at IS NULL)
);

CREATE INDEX resources_name_idx ON resources(name COLLATE NOCASE, id);

CREATE INDEX resources_category_order_idx
    ON resources(category, name COLLATE NOCASE, id);

CREATE INDEX resources_name_normalized_idx ON resources(name_normalized);

CREATE TABLE resource_references (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(trim(label)) BETWEEN 1 AND 120),
    url TEXT NOT NULL CHECK (length(url) BETWEEN 1 AND 4096),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64)
);

CREATE INDEX resource_references_resource_order_idx
    ON resource_references(resource_id, label COLLATE NOCASE, id);

CREATE TABLE resource_history_events (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'resource_created',
        'resource_updated',
        'resource_claimed',
        'reference_added',
        'reference_removed'
    )),
    summary TEXT NOT NULL CHECK (length(trim(summary)) BETWEEN 1 AND 200),
    metadata_json TEXT NOT NULL DEFAULT '{}' CHECK (
        json_valid(metadata_json) AND json_type(metadata_json) = 'object'
    ),
    occurred_at TEXT NOT NULL CHECK (length(occurred_at) BETWEEN 1 AND 64)
);

CREATE INDEX resource_history_events_resource_order_idx
    ON resource_history_events(resource_id, occurred_at, id);

-- Events are append-only. Deletion is reserved for the explicit resource purge path in P4-M7.
CREATE TRIGGER resource_history_events_no_update
BEFORE UPDATE ON resource_history_events
BEGIN
    SELECT RAISE(ABORT, 'resource history events are append-only');
END;
