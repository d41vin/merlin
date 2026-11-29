ALTER TABLE sync_operations ADD COLUMN operation_kind TEXT NOT NULL DEFAULT 'prototype'
    CHECK (operation_kind IN ('prototype', 'propagate', 'create'));
ALTER TABLE sync_operations ADD COLUMN destination_preexisted INTEGER NOT NULL DEFAULT 1
    CHECK (destination_preexisted IN (0, 1));
ALTER TABLE sync_operations ADD COLUMN docs_finalized INTEGER NOT NULL DEFAULT 0
    CHECK (docs_finalized IN (0, 1));
ALTER TABLE sync_operations ADD COLUMN recovery_detail TEXT;
ALTER TABLE sync_operations ADD COLUMN project_id TEXT REFERENCES projects(id) ON DELETE CASCADE;
ALTER TABLE sync_operations ADD COLUMN docs_root_id TEXT REFERENCES docs_roots(id) ON DELETE CASCADE;
ALTER TABLE sync_operations ADD COLUMN relative_path TEXT;

CREATE INDEX sync_operations_docs_idx
    ON sync_operations(project_id, docs_root_id, state, docs_finalized)
    WHERE project_id IS NOT NULL;

CREATE TABLE sync_conflicts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    repository_hash TEXT,
    backup_hash TEXT,
    base_hash TEXT,
    repository_head TEXT,
    repository_branch TEXT,
    status TEXT NOT NULL CHECK (status IN ('open', 'resolved')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX sync_conflicts_open_unique_idx
    ON sync_conflicts(docs_root_id, relative_path)
    WHERE status = 'open';

CREATE INDEX sync_conflicts_project_idx
    ON sync_conflicts(project_id, docs_root_id, status, created_at DESC);
