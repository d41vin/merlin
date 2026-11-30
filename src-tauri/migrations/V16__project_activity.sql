CREATE TABLE project_activity_events (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (source IN ('git', 'merlin')),
    event_type TEXT NOT NULL CHECK (event_type IN (
        'git_commit',
        'todo_completed',
        'milestone_status_changed',
        'document_changed',
        'project_archived',
        'project_restored',
        'resource_allocated'
    )),
    summary TEXT NOT NULL CHECK (length(trim(summary)) BETWEEN 1 AND 500),
    occurred_at TEXT NOT NULL CHECK (length(occurred_at) BETWEEN 1 AND 64),
    external_id TEXT CHECK (
        external_id IS NULL
        OR (
            length(external_id) IN (40, 64)
            AND external_id NOT GLOB '*[^0-9a-f]*'
        )
    ),
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    CHECK (
        (
            source = 'git'
            AND event_type = 'git_commit'
            AND external_id IS NOT NULL
        )
        OR (
            source = 'merlin'
            AND event_type != 'git_commit'
            AND external_id IS NULL
        )
    )
);

CREATE UNIQUE INDEX project_activity_events_external_id_idx
    ON project_activity_events(project_id, source, external_id)
    WHERE external_id IS NOT NULL;

CREATE INDEX project_activity_events_order_idx
    ON project_activity_events(project_id, occurred_at DESC, created_at DESC, id DESC);
