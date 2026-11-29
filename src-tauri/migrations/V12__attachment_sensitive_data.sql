ALTER TABLE attachments ADD COLUMN quarantine_state TEXT NOT NULL DEFAULT 'none'
    CHECK (quarantine_state IN ('none', 'quarantined'));
ALTER TABLE attachments ADD COLUMN quarantined_at TEXT;
ALTER TABLE attachments ADD COLUMN purged_at TEXT;

CREATE TABLE attachment_security_events (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    attachment_id TEXT,
    event_kind TEXT NOT NULL CHECK (event_kind IN ('import_refused', 'quarantined', 'purged')),
    categories TEXT,
    detail TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX attachment_security_events_project_idx
    ON attachment_security_events(project_id, created_at DESC);

CREATE INDEX attachment_security_events_attachment_idx
    ON attachment_security_events(attachment_id, created_at DESC);
