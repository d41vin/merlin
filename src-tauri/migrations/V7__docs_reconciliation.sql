CREATE TABLE docs_reconciliation_state (
    docs_root_id TEXT PRIMARY KEY REFERENCES docs_roots(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    last_observed_head TEXT,
    last_observed_branch TEXT,
    current_head TEXT,
    current_branch TEXT,
    context_status TEXT NOT NULL CHECK (context_status IN ('available', 'detached', 'unavailable', 'not_applicable')),
    context_changed INTEGER NOT NULL CHECK (context_changed IN (0, 1)),
    context_paused INTEGER NOT NULL CHECK (context_paused IN (0, 1)),
    pending_added INTEGER NOT NULL DEFAULT 0 CHECK (pending_added >= 0),
    pending_modified INTEGER NOT NULL DEFAULT 0 CHECK (pending_modified >= 0),
    pending_missing INTEGER NOT NULL DEFAULT 0 CHECK (pending_missing >= 0),
    last_reconciled_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE docs_reconciliation_items (
    id TEXT PRIMARY KEY,
    docs_root_id TEXT NOT NULL REFERENCES docs_roots(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    change_kind TEXT NOT NULL CHECK (change_kind IN ('added', 'modified', 'missing')),
    reference_hash TEXT,
    current_hash TEXT,
    detected_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (docs_root_id, relative_path)
);

CREATE INDEX docs_reconciliation_items_lookup_idx
    ON docs_reconciliation_items(project_id, docs_root_id, change_kind);
