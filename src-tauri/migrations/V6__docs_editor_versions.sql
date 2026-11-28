CREATE TABLE docs_folders (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    first_seen_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (docs_root_id, relative_path)
);

CREATE INDEX docs_folders_project_path_idx
    ON docs_folders(project_id, relative_path);

CREATE TABLE file_versions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('repository', 'backup', 'project_store')),
    content_hash TEXT NOT NULL,
    storage_reference TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    reason TEXT NOT NULL CHECK (reason IN ('save', 'create', 'checkpoint')),
    pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
    sequence INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (docs_root_id, relative_path, side, content_hash)
);

CREATE INDEX file_versions_lookup_idx
    ON file_versions(project_id, docs_root_id, relative_path, side, sequence DESC);

CREATE INDEX file_versions_storage_idx
    ON file_versions(storage_reference);

CREATE TABLE docs_edit_state (
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    active_side TEXT NOT NULL CHECK (active_side IN ('repository', 'backup', 'project_store')),
    active_hash TEXT NOT NULL,
    baseline_hash TEXT,
    pending INTEGER NOT NULL CHECK (pending IN (0, 1)),
    last_saved_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (docs_root_id, relative_path)
);

CREATE INDEX docs_edit_state_pending_idx
    ON docs_edit_state(project_id, docs_root_id, pending);

CREATE TABLE blocked_saves (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('repository', 'backup', 'project_store')),
    expected_hash TEXT NOT NULL,
    observed_hash TEXT,
    buffer_hash TEXT NOT NULL,
    buffer_reference TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('blocked', 'resolved')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX blocked_saves_lookup_idx
    ON blocked_saves(project_id, docs_root_id, state, created_at DESC);
