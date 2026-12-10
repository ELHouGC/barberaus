# Next Task — Inspect Signup Failure Recovery Boundaries

**Current branch:** `fix/a1-resend-verification`  
**Current PR:** [PR #7 — Explicit email verification resend](https://github.com/ELHouGC/barberaus/pull/7)  
**Status:** Backend resend is implemented; the verification screen now includes the explicit resend action. PR #7 remains open and unmerged.

## Completed resend slice

- Dedicated `resend_for_verification` service operation rotates an existing pending code or creates one when absent, then sends the fresh code to the email stored for the account.
- Compare-and-swap rotation prevents concurrent requests based on the same previous hash from both sending different codes.
- Conditional creation and the partial unique index enforce at most one pending code per user.
- Verification, resend/create and unverified-account cleanup use the account row as the consistent serialization point.
- The verification screen exposes **Resend verification email** after signup and after login redirects an unverified account to `/verify`.
- The UI uses the existing typed transport method and Pinia auth store action, provides loading/success/error states, disables conflicting verification actions while sending, and clears the old digits after a successful resend.
- English and French messages were added.

## Verification record

- User-run `cd server && cargo test`: **46 passed, 0 failed**.
- The user confirmed applying migration `20261210193000_one_pending_email_verification_per_user.sql` locally.
- End-to-end resend verification is intentionally deferred until later, as requested.
- The latest client UI changes have not yet been verified with `cd client && npm run build`; the previously reported successful build predates these changes.
- Repository formatting remains deferred to the planned formatting pass.
- Do not merge PR #7 without explicit approval.

## Next bounded task — signup failure matrix

Inspect the actual signup path across PostgreSQL account creation, CQRS/event-store publication or saga handling, verification-code preparation, and email delivery. Produce a failure matrix showing, for each boundary:

1. Which writes or external side effects have already happened.
2. What state remains if the next operation fails.
3. Whether a retry is safe or can duplicate/contradict prior state.
4. Whether an existing recovery, compensation or reconciliation path handles it.
5. The smallest reliable recovery contract that would prevent stranded or misleading accounts.

Read the production implementations and their tests before proposing behavior. Do not assume that a transactional outbox, compensation or retry worker already exists. Keep this as an inspection/design task first; do not implement cross-store recovery until the failure modes and required guarantees are evidenced.

## Explicit exclusions

- Do not add resend cooldown/rate limits until product/security policy is defined.
- Do not add an email outbox/worker or signup compensation as part of the resend UI change.
- Do not change existing CQRS events or aggregate semantics without an explicit design decision.
- No GitHub Actions workflow by default.
- No PR merge without explicit approval.

