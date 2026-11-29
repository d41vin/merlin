CREATE TABLE attachments (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    classification TEXT NOT NULL CHECK (classification IN ('shared', 'private')),
    display_name TEXT NOT NULL,
    storage_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    encryption_format TEXT CHECK (
        (classification = 'private' AND encryption_format = 'mlattch1') OR
        (classification = 'shared' AND encryption_format IS NULL)
    ),
    encryption_context TEXT,
    status TEXT NOT NULL CHECK (status IN ('available', 'removed')),
    created_at TEXT NOT NULL,
    removed_at TEXT,
    CHECK (
        (classification = 'private' AND encryption_context IS NOT NULL) OR
        (classification = 'shared' AND encryption_context IS NULL)
    )
);

CREATE INDEX attachments_project_idx
    ON attachments(project_id, classification, status, created_at DESC);

CREATE INDEX attachments_dedupe_idx
    ON attachments(project_id, classification, content_hash, status);

CREATE INDEX attachments_payload_idx
    ON attachments(project_id, storage_reference, status);

CREATE UNIQUE INDEX attachments_shared_path_unique_idx
    ON attachments(project_id, storage_reference)
    WHERE classification = 'shared' AND status = 'available';

CREATE TABLE attachment_references (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    document_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE UNIQUE INDEX attachment_references_unique_idx
    ON attachment_references(attachment_id, document_path);

CREATE INDEX attachment_references_project_idx
    ON attachment_references(project_id, attachment_id);

CREATE TABLE attachment_derivatives (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    derivative_kind TEXT NOT NULL CHECK (derivative_kind IN ('preview', 'thumbnail', 'version')),
    storage_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    encryption_format TEXT NOT NULL CHECK (encryption_format = 'mlattch1'),
    encryption_context TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX attachment_derivatives_attachment_idx
    ON attachment_derivatives(attachment_id, derivative_kind, created_at DESC);
