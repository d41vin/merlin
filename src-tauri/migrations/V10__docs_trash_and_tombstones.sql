CREATE TABLE deletion_tombstones (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'restored', 'purged')),
    reason TEXT NOT NULL CHECK (reason IN ('explicit_delete')),
    repository_head TEXT,
    repository_branch TEXT,
    deleted_at TEXT NOT NULL,
    restored_at TEXT,
    purged_at TEXT
);

CREATE UNIQUE INDEX deletion_tombstones_active_unique_idx
    ON deletion_tombstones(docs_root_id, relative_path)
    WHERE status = 'active';

CREATE INDEX deletion_tombstones_project_idx
    ON deletion_tombstones(project_id, docs_root_id, status, deleted_at DESC);

CREATE TABLE trash_entries (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    payload_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('available', 'restored', 'purged')),
    source_side TEXT NOT NULL CHECK (source_side IN ('repository', 'backup', 'project_store')),
    deleted_at TEXT NOT NULL,
    purge_after TEXT NOT NULL,
    restored_at TEXT,
    purged_at TEXT
);

CREATE UNIQUE INDEX trash_entries_available_unique_idx
    ON trash_entries(docs_root_id, relative_path)
    WHERE status = 'available';

CREATE INDEX trash_entries_project_idx
    ON trash_entries(project_id, docs_root_id, status, deleted_at DESC);
