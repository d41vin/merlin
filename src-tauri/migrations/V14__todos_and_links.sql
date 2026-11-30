CREATE TABLE todos (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    description TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (status IN ('todo', 'in_progress', 'done')),
    due_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT,
    CHECK ((status = 'done') = (completed_at IS NOT NULL))
);

CREATE INDEX todos_project_state_idx
    ON todos(project_id, status, due_at, created_at)
    WHERE project_id IS NOT NULL;

CREATE INDEX todos_standalone_state_idx
    ON todos(status, due_at, created_at)
    WHERE project_id IS NULL;

CREATE TABLE todo_docs (
    id TEXT PRIMARY KEY,
    todo_id TEXT NOT NULL REFERENCES todos(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL CHECK (length(relative_path) BETWEEN 1 AND 1024),
    created_at TEXT NOT NULL,
    UNIQUE (todo_id, project_id, relative_path)
);

CREATE INDEX todo_docs_todo_idx ON todo_docs(todo_id, created_at);
