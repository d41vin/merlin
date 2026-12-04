-- Phase 4 P4-M8: generalize the Phase 2 attachment ownership model from
-- project-only to explicit project/resource/account owners while preserving
-- every existing project attachment, document reference, derivative, and
-- security event. Resource/account attachments are private encrypted managed
-- copies; project shared assets and reference-count behavior are unchanged.

CREATE TABLE attachments_next (
    id TEXT PRIMARY KEY,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('project', 'resource', 'account')),
    owner_id TEXT NOT NULL,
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
    quarantine_state TEXT NOT NULL DEFAULT 'none'
        CHECK (quarantine_state IN ('none', 'quarantined')),
    quarantined_at TEXT,
    purged_at TEXT,
    created_at TEXT NOT NULL,
    removed_at TEXT,
    CHECK (
        (classification = 'private' AND encryption_context IS NOT NULL) OR
        (classification = 'shared' AND encryption_context IS NULL)
    ),
    CHECK (owner_type = 'project' OR classification = 'private')
);

INSERT INTO attachments_next (
    id, owner_type, owner_id, classification, display_name, storage_reference,
    content_hash, size_bytes, media_type, encryption_format, encryption_context,
    status, quarantine_state, quarantined_at, purged_at, created_at, removed_at
)
SELECT
    id, 'project', project_id, classification, display_name, storage_reference,
    content_hash, size_bytes, media_type, encryption_format, encryption_context,
    status, quarantine_state, quarantined_at, purged_at, created_at, removed_at
FROM attachments;

CREATE TABLE attachment_references_next (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    attachment_id TEXT NOT NULL REFERENCES attachments_next(id) ON DELETE CASCADE,
    document_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

INSERT INTO attachment_references_next (
    id, project_id, attachment_id, document_path, created_at
)
SELECT id, project_id, attachment_id, document_path, created_at
FROM attachment_references;

CREATE TABLE attachment_derivatives_next (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    attachment_id TEXT NOT NULL REFERENCES attachments_next(id) ON DELETE CASCADE,
    derivative_kind TEXT NOT NULL CHECK (derivative_kind IN ('preview', 'thumbnail', 'version')),
    storage_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    encryption_format TEXT NOT NULL CHECK (encryption_format = 'mlattch1'),
    encryption_context TEXT NOT NULL,
    created_at TEXT NOT NULL
);

INSERT INTO attachment_derivatives_next (
    id, project_id, attachment_id, derivative_kind, storage_reference, content_hash,
    size_bytes, media_type, encryption_format, encryption_context, created_at
)
SELECT
    id, project_id, attachment_id, derivative_kind, storage_reference, content_hash,
    size_bytes, media_type, encryption_format, encryption_context, created_at
FROM attachment_derivatives;

DROP TABLE attachment_references;
DROP TABLE attachment_derivatives;
DROP TABLE attachments;

ALTER TABLE attachments_next RENAME TO attachments;
ALTER TABLE attachment_references_next RENAME TO attachment_references;
ALTER TABLE attachment_derivatives_next RENAME TO attachment_derivatives;

CREATE INDEX attachments_owner_idx
    ON attachments(owner_type, owner_id, classification, status, created_at DESC);

CREATE INDEX attachments_dedupe_idx
    ON attachments(owner_type, owner_id, classification, content_hash, status);

CREATE INDEX attachments_payload_idx
    ON attachments(owner_type, owner_id, storage_reference, status);

CREATE UNIQUE INDEX attachments_shared_path_unique_idx
    ON attachments(owner_type, owner_id, storage_reference)
    WHERE classification = 'shared' AND status = 'available';

CREATE UNIQUE INDEX attachment_references_unique_idx
    ON attachment_references(attachment_id, document_path);

CREATE INDEX attachment_references_project_idx
    ON attachment_references(project_id, attachment_id);

CREATE INDEX attachment_derivatives_attachment_idx
    ON attachment_derivatives(attachment_id, derivative_kind, created_at DESC);

-- Owner references are metadata links. The canonical owner is inserted at
-- import; another resource/account record can link to the same attachment
-- without copying the encrypted payload. Existing project rows are their own
-- canonical owner and gain one reference so the generalized model is uniform.
CREATE TABLE attachment_owner_references (
    id TEXT PRIMARY KEY,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('project', 'resource', 'account')),
    owner_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE UNIQUE INDEX attachment_owner_references_unique_idx
    ON attachment_owner_references(attachment_id, owner_type, owner_id);

CREATE INDEX attachment_owner_references_owner_idx
    ON attachment_owner_references(owner_type, owner_id, created_at DESC);

INSERT INTO attachment_owner_references (id, attachment_id, owner_type, owner_id, created_at)
SELECT 'v25-owner-' || id, id, owner_type, owner_id, created_at
FROM attachments;

-- Security events are audit metadata only. Generalize their owner in the same
-- way so resource/account import refusals, quarantine, and purge can be
-- recorded without inventing a project identifier.
CREATE TABLE attachment_security_events_next (
    id TEXT PRIMARY KEY,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('project', 'resource', 'account')),
    owner_id TEXT NOT NULL,
    attachment_id TEXT,
    event_kind TEXT NOT NULL CHECK (event_kind IN ('import_refused', 'quarantined', 'purged')),
    categories TEXT,
    detail TEXT,
    created_at TEXT NOT NULL
);

INSERT INTO attachment_security_events_next (
    id, owner_type, owner_id, attachment_id, event_kind, categories, detail, created_at
)
SELECT id, 'project', project_id, attachment_id, event_kind, categories, detail, created_at
FROM attachment_security_events;

DROP TABLE attachment_security_events;

ALTER TABLE attachment_security_events_next RENAME TO attachment_security_events;

CREATE INDEX attachment_security_events_owner_idx
    ON attachment_security_events(owner_type, owner_id, created_at DESC);

CREATE INDEX attachment_security_events_attachment_idx
    ON attachment_security_events(attachment_id, created_at DESC);
