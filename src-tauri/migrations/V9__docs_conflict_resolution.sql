ALTER TABLE sync_conflicts ADD COLUMN resolution_action TEXT
    CHECK (resolution_action IN (
        'keep_repository', 'keep_backup', 'save_both', 'resolved_content', 'propagated'
    ));
ALTER TABLE sync_conflicts ADD COLUMN resolved_at TEXT;
ALTER TABLE sync_conflicts ADD COLUMN resolved_hash TEXT;
ALTER TABLE sync_conflicts ADD COLUMN saved_path TEXT;
ALTER TABLE sync_conflicts ADD COLUMN resolved_by TEXT;

CREATE INDEX sync_conflicts_resolved_idx
    ON sync_conflicts(project_id, docs_root_id, status, resolved_at DESC)
    WHERE status = 'resolved';
