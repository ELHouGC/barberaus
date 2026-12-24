# Authentication and Session Architecture

## Current flow

1. Signup creates credentials and begins email verification. Every account starts with the client experience; signup has no account-type selector.
2. Verification activates the account and initializes its client profile through the durable recovery workflow.
3. Login and successful verification create an authenticated session in the `CLIENT` workspace.
4. The access JWT carries the selected `active_workspace` (`CLIENT` or `BARBER`).
5. Redis refresh-session metadata stores the same workspace. Refresh rotation preserves it.
6. The session response includes account identity, current `active_workspace`, and `has_barber_profile` resolved from the database.
7. The client keeps the access token in memory, attempts refresh on startup and shares one refresh request among concurrent unauthorized requests.
8. Logout revokes/blacklists the access token, terminates the Redis refresh session and clears local state/cookie.

## Capability is not workspace

These are separate facts:

- **Barber capability:** the authenticated account owns a row in `barber_profiles`, determined by `barber_profiles.user_id = user_id`.
- **Active workspace:** the workspace selected for this session, represented by `active_workspace` in the JWT and Redis refresh metadata.

The ownership query is equivalent to:

```sql
SELECT EXISTS (
    SELECT 1
    FROM barber_profiles
    WHERE user_id = $1
);
```

A directory profile with `user_id IS NULL` is not owned by a signed-in account. The unique constraint on `barber_profiles.user_id` continues to enforce at most one owned barber profile per account.

Login and verification always default to `CLIENT`, including for accounts that already have barber capability. The auth response reports the values separately:

- `user.has_barber_profile`: freshly resolved from `barber_profiles.user_id`.
- `user.active_workspace`: the workspace represented by the session.

The protected `POST /auth/session/workspace` operation accepts `CLIENT` or `BARBER`. Switching to `CLIENT` is allowed for any authenticated account; switching to `BARBER` requires canonical ownership through `barber_profiles.user_id`. The endpoint verifies that the refresh credential belongs to the same account and current workspace as the access token, then atomically replaces the refresh credential and blacklists the old access token before returning the new session.

## Token and refresh compatibility

New JWTs and Redis refresh metadata use `active_workspace`. The decoder accepts the previous `active_profile` key as an alias so existing development tokens/refresh metadata remain readable during this transition. Newly minted credentials use the new key.

Refresh rotation retains the selected workspace. Capability is re-queried from PostgreSQL for every refreshed session response rather than copied into Redis as a second ownership record.

The legacy `user_credentials.is_barber_profile_active` column has been dropped by a migration that runs after the discovery-profile migration's one-time backfill. The old `BarberProfileEnabled` account event remains deserializable for replay but is ignored by the account projection and is not used for ownership.

## Components

- Argon2 password hashing.
- JWT access-token claims with `active_workspace`.
- Redis-backed refresh-session data and token blacklist.
- HttpOnly refresh cookie transport.
- Email verification service and repository.
- Resend in production; console sender in development.
- Auth middleware and typed authenticated context.

## Security requirements

- Server is authoritative for identity, account state, barber ownership and authorization.
- Never trust a user ID supplied by the client to select an owned profile or workspace.
- Never log passwords, verification codes, access tokens, refresh tokens or provider secrets.
- Keep cookie create/refresh/clear attributes consistent.
- Review Secure, SameSite, Path, domain, expiry and CORS behavior together for local development and HTTPS production.
- Test token rotation, expired/invalid refresh credentials, logout and concurrent refresh requests.

## Verified source follow-up

In `server/src/transport/http/auth_cookies.rs`, cookie creation uses SameSite=Strict, while clearing uses SameSite=Lax. The create cookie does not set Secure although nearby comments describe a secure cookie. This mismatch remains a separate security follow-up and is not changed by B1.

## Open decisions

- Barber workspace navigation/screens and the final product UX for the Client/Barber workspace switch.
- Shop tenant context and multi-shop switching inside the Barber workspace; this is not implemented and is recorded in proposed [ADR-0008](../delivery/decisions/ADR-0008-shop-tenant-context-and-switching.md). Finalize the contract and server-side tenant enforcement during B2 backend finalization, before backend acceptance; integrate the selected-shop experience during the subsequent B2 frontend pass, before B3.
- Exact token/access lifetime and refresh-session policy.
- Multi-device session policy.
- Account recovery and credential revocation across all devices.
- Final age/registration-field policy.
