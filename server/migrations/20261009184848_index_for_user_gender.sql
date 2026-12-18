-- Demographics Index (Gender filtering)
CREATE INDEX IF NOT EXISTS idx_account_views_identity_gender
ON account_views ((payload->'identity'->>'gender'))
WHERE payload->'identity'->>'gender' IS NOT NULL;
