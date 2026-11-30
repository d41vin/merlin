CREATE TABLE launch_actions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    action_kind TEXT NOT NULL CHECK (action_kind IN (
        'application',
        'terminal',
        'url',
        'folder'
    )),
    executable_path TEXT,
    arguments_json TEXT NOT NULL DEFAULT '[]' CHECK (
        json_valid(arguments_json)
        AND json_type(arguments_json) = 'array'
    ),
    working_directory TEXT,
    url TEXT,
    folder_path TEXT,
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64),
    CHECK (
        (
            action_kind IN ('application', 'terminal')
            AND executable_path IS NOT NULL
            AND length(executable_path) > 0
            AND url IS NULL
            AND folder_path IS NULL
        )
        OR (
            action_kind = 'url'
            AND url IS NOT NULL
            AND length(url) > 0
            AND executable_path IS NULL
            AND working_directory IS NULL
            AND folder_path IS NULL
            AND arguments_json = '[]'
        )
        OR (
            action_kind = 'folder'
            AND folder_path IS NOT NULL
            AND length(folder_path) > 0
            AND executable_path IS NULL
            AND working_directory IS NULL
            AND url IS NULL
            AND arguments_json = '[]'
        )
    )
);

CREATE INDEX launch_actions_project_order_idx
    ON launch_actions(project_id, name COLLATE NOCASE, id);
