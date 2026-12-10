-- Keep at most one usable verification code per account.
-- If older deployments already contain duplicate pending rows, retain the
-- most recently created one so only the latest issued code remains valid.
WITH ranked_pending AS (
    SELECT
        id,
        ROW_NUMBER() OVER (
            PARTITION BY user_id
            ORDER BY created_at DESC, id DESC
        ) AS pending_rank
    FROM email_verifications
    WHERE verified_at IS NULL
)
DELETE FROM email_verifications AS verification
USING ranked_pending
WHERE verification.id = ranked_pending.id
  AND ranked_pending.pending_rank > 1;

-- ON CONFLICT in the repository's conditional insert uses this partial index.
CREATE UNIQUE INDEX uq_email_verifications_one_pending_per_user
    ON email_verifications(user_id)
    WHERE verified_at IS NULL;
