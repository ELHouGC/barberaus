-- Durable recovery work created in the same transaction as account activation.
-- Jobs are retained after completion for auditability and deduplication.
CREATE TABLE verification_recovery_outbox (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES user_credentials(user_id) ON DELETE CASCADE,
    message_type TEXT NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'completed')),
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    available_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lease_token UUID,
    locked_until TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    CONSTRAINT uq_verification_recovery_message_user
        UNIQUE (message_type, user_id),
    CONSTRAINT ck_verification_recovery_lease
        CHECK (
            (status = 'processing' AND lease_token IS NOT NULL AND locked_until IS NOT NULL)
            OR
            (status <> 'processing' AND lease_token IS NULL AND locked_until IS NULL)
        ),
    CONSTRAINT ck_verification_recovery_completion
        CHECK (
            (status = 'completed' AND completed_at IS NOT NULL)
            OR
            (status <> 'completed' AND completed_at IS NULL)
        )
);

CREATE INDEX idx_verification_recovery_pending
    ON verification_recovery_outbox (available_at, created_at)
    WHERE status = 'pending';

CREATE INDEX idx_verification_recovery_expired_leases
    ON verification_recovery_outbox (locked_until)
    WHERE status = 'processing';

CREATE INDEX idx_verification_recovery_user_claim
    ON verification_recovery_outbox (user_id, available_at)
    WHERE message_type = 'complete_email_verification'
      AND status IN ('pending', 'processing');

-- Existing active accounts predate the outbox. Queue them too so a deployment
-- repairs accounts stranded by the old best-effort saga.
INSERT INTO verification_recovery_outbox (user_id, message_type, payload)
SELECT
    user_id,
    'complete_email_verification',
    jsonb_build_object('version', 1)
FROM user_credentials
WHERE is_account_active = TRUE
ON CONFLICT (message_type, user_id) DO NOTHING;
