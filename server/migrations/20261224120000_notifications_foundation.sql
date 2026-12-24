-- Durable, workspace-scoped notification inbox and dispatch outbox.
--
-- Notifications are private to an account AND one authenticated workspace.
-- Shop lifecycle events are written to BARBER; client-domain events use CLIENT.
-- The inbox row and its channel outbox rows are inserted in the same transaction
-- as the source projection/audit transition by PgNotificationRepository.

CREATE TABLE notifications (
    id UUID PRIMARY KEY,
    recipient_user_id UUID NOT NULL
        REFERENCES user_credentials(user_id) ON DELETE CASCADE,

    workspace_scope TEXT NOT NULL
        CHECK (workspace_scope IN ('CLIENT', 'BARBER')),
    notification_type TEXT NOT NULL
        CHECK (length(trim(notification_type)) > 0),
    payload JSONB NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(payload) = 'object'),

    source_aggregate_type TEXT NOT NULL
        CHECK (length(trim(source_aggregate_type)) > 0),
    source_aggregate_id TEXT NOT NULL
        CHECK (length(trim(source_aggregate_id)) > 0),
    source_event_sequence BIGINT NOT NULL
        CHECK (source_event_sequence > 0),

    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    read_at TIMESTAMPTZ,

    -- A replayed source event cannot create the same notification twice for
    -- the same account/workspace/type. Different recipients remain independent.
    CONSTRAINT uq_notifications_source_recipient_workspace_type
        UNIQUE (
            source_aggregate_type,
            source_aggregate_id,
            source_event_sequence,
            recipient_user_id,
            workspace_scope,
            notification_type
        )
);

CREATE INDEX idx_notifications_inbox
    ON notifications (
        recipient_user_id,
        workspace_scope,
        created_at DESC,
        id DESC
    );

CREATE INDEX idx_notifications_unread
    ON notifications (
        recipient_user_id,
        workspace_scope,
        created_at DESC,
        id DESC
    )
    WHERE read_at IS NULL;

COMMENT ON TABLE notifications IS
    'Durable account inbox. Every row belongs to exactly one CLIENT or BARBER workspace; realtime and push are delivery signals, not inbox storage.';

CREATE TABLE notification_outbox (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    notification_id UUID NOT NULL
        REFERENCES notifications(id) ON DELETE CASCADE,
    delivery_channel TEXT NOT NULL
        CHECK (delivery_channel IN ('realtime', 'push')),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'completed')),
    attempt_count INTEGER NOT NULL DEFAULT 0
        CHECK (attempt_count >= 0),
    available_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    lease_token UUID,
    locked_until TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    completed_at TIMESTAMPTZ,

    CONSTRAINT uq_notification_outbox_notification_channel
        UNIQUE (notification_id, delivery_channel),
    CONSTRAINT ck_notification_outbox_lease
        CHECK (
            (status = 'processing' AND lease_token IS NOT NULL AND locked_until IS NOT NULL)
            OR
            (status <> 'processing' AND lease_token IS NULL AND locked_until IS NULL)
        ),
    CONSTRAINT ck_notification_outbox_completion
        CHECK (
            (status = 'completed' AND completed_at IS NOT NULL)
            OR
            (status <> 'completed' AND completed_at IS NULL)
        )
);

CREATE INDEX idx_notification_outbox_pending
    ON notification_outbox (available_at, created_at)
    WHERE status = 'pending';

CREATE INDEX idx_notification_outbox_expired_leases
    ON notification_outbox (locked_until)
    WHERE status = 'processing';

COMMENT ON TABLE notification_outbox IS
    'Durable per-notification dispatch intent. Realtime and push are independent at-least-once channels; clients deduplicate by notification ID.';
