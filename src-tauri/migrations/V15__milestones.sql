CREATE TABLE milestones (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL DEFAULT '' CHECK (length(trim(title)) <= 200),
    description TEXT NOT NULL DEFAULT '',
    target_date TEXT,
    status TEXT NOT NULL CHECK (status IN ('upcoming', 'completed', 'cancelled')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX milestones_project_status_idx
    ON milestones(project_id, status, target_date, created_at, id);
