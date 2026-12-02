CREATE TABLE resource_accounts (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    label TEXT NOT NULL CHECK (length(trim(label)) BETWEEN 1 AND 120),
    email TEXT CHECK (email IS NULL OR length(email) BETWEEN 1 AND 320),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 10000),
    account_status TEXT NOT NULL CHECK (
        account_status IN ('active', 'idle', 'unassigned', 'archived')
    ),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64)
);

CREATE INDEX resource_accounts_resource_order_idx
    ON resource_accounts(resource_id, label COLLATE NOCASE, id);

CREATE INDEX resource_accounts_resource_status_idx
    ON resource_accounts(resource_id, account_status, id);

CREATE TABLE allowances (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    account_id TEXT REFERENCES resource_accounts(id) ON DELETE CASCADE,
    overrides_allowance_id TEXT REFERENCES allowances(id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    scope TEXT NOT NULL CHECK (scope IN ('resource_shared', 'account_specific')),
    initial_amount TEXT CHECK (
        initial_amount IS NULL OR (
            length(initial_amount) BETWEEN 1 AND 40
            AND initial_amount GLOB '[0-9]*'
            AND initial_amount NOT GLOB '*[^0-9.]*'
            AND substr(initial_amount, -1) <> '.'
            AND length(initial_amount) - length(replace(initial_amount, '.', '')) <= 1
        )
    ),
    consumed_amount TEXT CHECK (
        consumed_amount IS NULL OR (
            length(consumed_amount) BETWEEN 1 AND 40
            AND consumed_amount GLOB '[0-9]*'
            AND consumed_amount NOT GLOB '*[^0-9.]*'
            AND substr(consumed_amount, -1) <> '.'
            AND length(consumed_amount) - length(replace(consumed_amount, '.', '')) <= 1
        )
    ),
    remaining_amount TEXT CHECK (
        remaining_amount IS NULL OR (
            length(remaining_amount) BETWEEN 1 AND 40
            AND remaining_amount GLOB '[0-9]*'
            AND remaining_amount NOT GLOB '*[^0-9.]*'
            AND substr(remaining_amount, -1) <> '.'
            AND length(remaining_amount) - length(replace(remaining_amount, '.', '')) <= 1
        )
    ),
    unit TEXT NOT NULL CHECK (length(trim(unit)) BETWEEN 1 AND 40),
    reset_type TEXT NOT NULL CHECK (
        reset_type IN ('none', 'daily', 'weekly', 'monthly', 'fixed_date', 'rolling_window', 'custom_date')
    ),
    reset_at TEXT CHECK (reset_at IS NULL OR length(reset_at) BETWEEN 1 AND 64),
    expires_at TEXT CHECK (expires_at IS NULL OR length(expires_at) BETWEEN 1 AND 64),
    allowance_status TEXT NOT NULL CHECK (
        allowance_status IN ('expected', 'stale', 'unknown', 'verified')
    ),
    last_verified_at TEXT CHECK (last_verified_at IS NULL OR length(last_verified_at) BETWEEN 1 AND 64),
    aggregation_group TEXT CHECK (
        aggregation_group IS NULL OR length(trim(aggregation_group)) BETWEEN 1 AND 120
    ),
    aggregation_basis TEXT CHECK (
        aggregation_basis IS NULL OR aggregation_basis IN ('provider_confirmed', 'manually_declared')
    ),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 10000),
    created_at TEXT NOT NULL CHECK (length(created_at) BETWEEN 1 AND 64),
    updated_at TEXT NOT NULL CHECK (length(updated_at) BETWEEN 1 AND 64),
    CHECK (
        (scope = 'resource_shared' AND account_id IS NULL AND overrides_allowance_id IS NULL)
        OR (scope = 'account_specific' AND account_id IS NOT NULL)
    ),
    CHECK (overrides_allowance_id IS NULL OR scope = 'account_specific'),
    CHECK (overrides_allowance_id IS NULL OR overrides_allowance_id <> id),
    CHECK ((aggregation_group IS NULL) = (aggregation_basis IS NULL))
);

CREATE INDEX allowances_resource_scope_idx ON allowances(resource_id, scope, id);

CREATE INDEX allowances_account_order_idx ON allowances(account_id, name COLLATE NOCASE, id);

CREATE UNIQUE INDEX allowances_account_override_unique_idx
    ON allowances(account_id, overrides_allowance_id)
    WHERE overrides_allowance_id IS NOT NULL;

CREATE TRIGGER allowances_account_resource_insert
BEFORE INSERT ON allowances
WHEN NEW.account_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'allowance account must belong to the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM resource_accounts
        WHERE id = NEW.account_id AND resource_id = NEW.resource_id
    );
END;

CREATE TRIGGER allowances_account_resource_update
BEFORE UPDATE OF account_id, resource_id ON allowances
WHEN NEW.account_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'allowance account must belong to the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM resource_accounts
        WHERE id = NEW.account_id AND resource_id = NEW.resource_id
    );
END;

CREATE TRIGGER allowances_override_insert
BEFORE INSERT ON allowances
WHEN NEW.overrides_allowance_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'override must reference a resource-shared allowance on the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM allowances
        WHERE id = NEW.overrides_allowance_id
            AND resource_id = NEW.resource_id
            AND scope = 'resource_shared'
    );
END;

CREATE TRIGGER allowances_override_update
BEFORE UPDATE OF overrides_allowance_id, resource_id, scope ON allowances
WHEN NEW.overrides_allowance_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'override must reference a resource-shared allowance on the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM allowances
        WHERE id = NEW.overrides_allowance_id
            AND resource_id = NEW.resource_id
            AND scope = 'resource_shared'
    );
END;

CREATE TRIGGER allowances_overridden_shared_guard
BEFORE UPDATE OF scope, resource_id ON allowances
WHEN EXISTS (
    SELECT 1 FROM allowances WHERE overrides_allowance_id = OLD.id
)
BEGIN
    SELECT RAISE(ABORT, 'a shared allowance with overrides must remain resource-shared')
    WHERE NEW.scope <> 'resource_shared' OR NEW.resource_id <> OLD.resource_id;
END;

-- Extend the append-only history stream with account and allowance events.
CREATE TABLE resource_history_events_next (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'resource_created',
        'resource_updated',
        'resource_claimed',
        'reference_added',
        'reference_removed',
        'account_created',
        'account_updated',
        'account_status_changed',
        'allowance_created',
        'allowance_updated',
        'allowance_status_changed'
    )),
    summary TEXT NOT NULL CHECK (length(trim(summary)) BETWEEN 1 AND 200),
    metadata_json TEXT NOT NULL DEFAULT '{}' CHECK (
        json_valid(metadata_json) AND json_type(metadata_json) = 'object'
    ),
    occurred_at TEXT NOT NULL CHECK (length(occurred_at) BETWEEN 1 AND 64)
);

INSERT INTO resource_history_events_next (
    id, resource_id, event_type, summary, metadata_json, occurred_at
)
SELECT id, resource_id, event_type, summary, metadata_json, occurred_at
FROM resource_history_events;

DROP TABLE resource_history_events;

ALTER TABLE resource_history_events_next RENAME TO resource_history_events;

CREATE INDEX resource_history_events_resource_order_idx
    ON resource_history_events(resource_id, occurred_at, id);

-- Events are append-only. Deletion is reserved for the explicit resource purge path in P4-M7.
CREATE TRIGGER resource_history_events_no_update
BEFORE UPDATE ON resource_history_events
BEGIN
    SELECT RAISE(ABORT, 'resource history events are append-only');
END;
