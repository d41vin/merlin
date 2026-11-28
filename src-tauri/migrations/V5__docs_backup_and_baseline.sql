CREATE TABLE docs_backup_state (
    docs_root_id TEXT PRIMARY KEY REFERENCES docs_roots(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    state TEXT NOT NULL CHECK (state IN ('current', 'stale', 'recovery_required', 'deferred')),
    docs_root_relative_path TEXT NOT NULL,
    enrolled_at TEXT,
    last_refreshed_at TEXT,
    last_verified_at TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE docs_backup_files (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    source_hash TEXT,
    backup_hash TEXT,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    status TEXT NOT NULL CHECK (status IN ('backed_up', 'source_missing', 'backup_divergent', 'unreadable')),
    backed_up_at TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (docs_root_id, relative_path)
);

CREATE INDEX docs_backup_files_project_path_idx
    ON docs_backup_files(project_id, relative_path);

CREATE TABLE docs_baselines (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    repository_hash TEXT NOT NULL,
    backup_hash TEXT NOT NULL,
    repository_head TEXT,
    repository_branch TEXT,
    state TEXT NOT NULL CHECK (state IN ('current', 'stale', 'recovery_required')),
    recorded_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (docs_root_id, relative_path)
);

CREATE INDEX docs_baselines_project_path_idx
    ON docs_baselines(project_id, relative_path);
