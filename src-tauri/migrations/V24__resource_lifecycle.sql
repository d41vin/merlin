-- Resource archive, account archive, allowance trash, and the 30-day recovery
-- window. No new allowance status enum is introduced and no deletion path
-- bypasses archive/trash. Nothing is deleted on a timer: purge is explicit and
-- evaluated only when the user acts.

-- Account archive metadata. The existing account_status value 'archived' is the
-- trash state; these columns record when it entered the window and which ordinary
-- status restore returns to deterministically.
ALTER TABLE resource_accounts ADD COLUMN archived_at TEXT
    CHECK (archived_at IS NULL OR length(archived_at) BETWEEN 1 AND 64);

ALTER TABLE resource_accounts ADD COLUMN status_before_archive TEXT
    CHECK (
        status_before_archive IS NULL
        OR status_before_archive IN ('active', 'idle', 'unassigned')
    );

CREATE INDEX resource_accounts_archive_idx ON resource_accounts(archived_at, id);

-- Allowance trash metadata. The allowance_status enum is unchanged; trashed_at
-- is the explicit removal state and all source values and usage records remain.
ALTER TABLE allowances ADD COLUMN trashed_at TEXT
    CHECK (trashed_at IS NULL OR length(trashed_at) BETWEEN 1 AND 64);

ALTER TABLE allowances ADD COLUMN trash_reason TEXT
    CHECK (trash_reason IS NULL OR length(trash_reason) <= 2000);

CREATE INDEX allowances_trash_idx ON allowances(trashed_at, resource_id, id);

-- Backfill archive metadata for rows archived before this lifecycle existed. The
-- fallback prior status is deterministic: claimed rows were owned, others were
-- potential. Accounts restore to Unassigned when no prior ordinary status exists.
UPDATE resources
SET status_before_archive = CASE
    WHEN claimed_at IS NOT NULL THEN 'owned'
    ELSE 'potential'
END
WHERE ownership_status = 'archived' AND status_before_archive IS NULL;

UPDATE resource_accounts
SET archived_at = updated_at,
    status_before_archive = COALESCE(status_before_archive, 'unassigned')
WHERE account_status = 'archived' AND archived_at IS NULL;

-- An override target must be a live resource-shared allowance. A trashed shared
-- allowance is resolved explicitly by updating or removing dependent overrides;
-- it is never silently re-pointed by a foreign key action.
DROP TRIGGER allowances_override_insert;

CREATE TRIGGER allowances_override_insert
BEFORE INSERT ON allowances
WHEN NEW.overrides_allowance_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'override must reference a live resource-shared allowance on the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM allowances
        WHERE id = NEW.overrides_allowance_id
            AND resource_id = NEW.resource_id
            AND scope = 'resource_shared'
            AND trashed_at IS NULL
    );
END;

DROP TRIGGER allowances_override_update;

CREATE TRIGGER allowances_override_update
BEFORE UPDATE OF overrides_allowance_id, resource_id, scope ON allowances
WHEN NEW.overrides_allowance_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'override must reference a live resource-shared allowance on the same resource')
    WHERE NOT EXISTS (
        SELECT 1 FROM allowances
        WHERE id = NEW.overrides_allowance_id
            AND resource_id = NEW.resource_id
            AND scope = 'resource_shared'
            AND trashed_at IS NULL
    );
END;

-- A shared allowance with dependent overrides cannot be moved to trash until the
-- user resolves those overrides explicitly.
CREATE TRIGGER allowances_shared_trash_guard
BEFORE UPDATE OF trashed_at ON allowances
WHEN NEW.trashed_at IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'resolve dependent overrides before trashing a shared allowance')
    WHERE EXISTS (
        SELECT 1 FROM allowances WHERE overrides_allowance_id = OLD.id
    );
END;

-- Permanent deletion of a resource is only reachable through the archive-first
-- purge path. No other application path deletes a resource row.
CREATE TRIGGER resources_purge_guard
BEFORE DELETE ON resources
WHEN OLD.ownership_status <> 'archived'
BEGIN
    SELECT RAISE(ABORT, 'only archived resources can be permanently deleted');
END;

-- Extend the append-only history stream with allocation, archive, and trash
-- events. Summaries remain fixed and content-free; no name, note, reason,
-- credential, attachment, or document content is copied here.
CREATE TABLE resource_history_events_next (
    id TEXT PRIMARY KEY,
    resource_id TEXT NOT NULL REFERENCES resources(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'resource_created',
        'resource_updated',
        'resource_claimed',
        'resource_archived',
        'resource_restored',
        'resource_allocated',
        'resource_unallocated',
        'reference_added',
        'reference_removed',
        'account_created',
        'account_updated',
        'account_status_changed',
        'account_archived',
        'account_restored',
        'allowance_created',
        'allowance_updated',
        'allowance_status_changed',
        'allowance_trashed',
        'allowance_restored',
        'usage_recorded',
        'allowance_verified',
        'credential_created',
        'credential_updated',
        'credential_archived',
        'model_created',
        'model_updated',
        'model_active_changed',
        'model_association_added',
        'model_association_updated',
        'model_association_removed'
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

-- Events are append-only. Deletion is reserved for the explicit resource purge
-- path in P4-M7.
CREATE TRIGGER resource_history_events_no_update
BEFORE UPDATE ON resource_history_events
BEGIN
    SELECT RAISE(ABORT, 'resource history events are append-only');
END;
