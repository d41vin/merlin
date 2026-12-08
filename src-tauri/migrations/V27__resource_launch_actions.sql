-- Generalize typed launch actions from project-only ownership to explicit
-- project or resource ownership. Existing Phase 3 project rows migrate unchanged
-- and keep their behavior; no second launch-action table is introduced.
CREATE TABLE launch_actions_next (
    id TEXT PRIMARY KEY,
    owner_type TEXT NOT NULL CHECK (owner_type IN ('project', 'resource')),
    owner_id TEXT NOT NULL CHECK (length(owner_id) = 36),
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    action_kind TEXT NOT NULL CHECK (action_kind IN (
        'application',
        'terminal',
        'url',
        'folder'
    )),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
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

INSERT INTO launch_actions_next (
    id, owner_type, owner_id, name, action_kind, enabled, executable_path,
    arguments_json, working_directory, url, folder_path, created_at, updated_at
)
SELECT
    id, 'project', project_id, name, action_kind, 1, executable_path,
    arguments_json, working_directory, url, folder_path, created_at, updated_at
FROM launch_actions;

DROP TABLE launch_actions;

ALTER TABLE launch_actions_next RENAME TO launch_actions;

CREATE INDEX launch_actions_owner_order_idx
    ON launch_actions(owner_type, owner_id, name COLLATE NOCASE, id);
