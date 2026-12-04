-- Phase 4 P4-M9: encrypted attachment revisions, a 30-day encrypted trash,
-- and tracked export staging/completion metadata for resource/account
-- attachments. Project attachment behavior is unchanged. Every managed
-- payload class uses the D-080 MLATTCH1 envelope with its own context; the
-- metadata tables never store plaintext content.

CREATE TABLE attachment_revisions (
    id TEXT PRIMARY KEY,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    storage_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    encryption_format TEXT NOT NULL CHECK (encryption_format = 'mlattch1'),
    encryption_context TEXT NOT NULL,
    created_at TEXT NOT NULL
);

-- Revisions are content-hash deduplicated per attachment. Reusing an existing
-- revision touches created_at so the bounded retention window reflects use.
CREATE UNIQUE INDEX attachment_revisions_dedupe_idx
    ON attachment_revisions(attachment_id, content_hash);

CREATE INDEX attachment_revisions_attachment_idx
    ON attachment_revisions(attachment_id, created_at DESC, id DESC);

CREATE TABLE attachment_trash (
    id TEXT PRIMARY KEY,
    attachment_id TEXT NOT NULL UNIQUE REFERENCES attachments(id) ON DELETE CASCADE,
    resource_id TEXT NOT NULL,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('resource', 'account')),
    owner_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    storage_reference TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    media_type TEXT NOT NULL,
    encryption_context TEXT NOT NULL,
    trashed_at TEXT NOT NULL
);

CREATE INDEX attachment_trash_resource_idx
    ON attachment_trash(resource_id, trashed_at DESC);

CREATE INDEX attachment_trash_owner_idx
    ON attachment_trash(owner_type, owner_id, trashed_at DESC);

-- Pending export staging is tracked before a same-directory plaintext staging
-- file is written so a crash cannot leave untracked temporary material.
-- Completed exports are reported by purge and never modified or recalled.
CREATE TABLE attachment_exports (
    id TEXT PRIMARY KEY,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('pending', 'completed')),
    staging_path TEXT,
    export_path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    completed_at TEXT,
    CHECK (
        (status = 'pending' AND staging_path IS NOT NULL) OR
        (status = 'completed' AND staging_path IS NULL)
    )
);

CREATE INDEX attachment_exports_attachment_idx
    ON attachment_exports(attachment_id, status, created_at DESC);
