ALTER TABLE projects ADD COLUMN archived_at TEXT;

ALTER TABLE projects ADD COLUMN archive_reason TEXT;

ALTER TABLE projects ADD COLUMN chatgpt_project_url TEXT;

ALTER TABLE projects ADD COLUMN status_before_archive TEXT
    CHECK (
        status_before_archive IS NULL
        OR status_before_archive IN ('planned', 'active', 'passive')
    );
