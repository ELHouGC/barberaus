# Authentication and Session Architecture

## Current flow

The current code and server/client guides describe this lifecycle:

1. Signup creates account credentials and begins email verification.
2. Verification activates the account and initializes a client profile through a saga.
3. Login verifies credentials and returns an access token while setting a refresh credential.
4. Client keeps the access token in memory.
5. Client attempts refresh on startup and shares a single refresh request among concurrent unauthorized requests.
6. Logout revokes/blacklists the access token, terminates the Redis refresh session, and clears local state/cookie.

## Components

- Argon2 password hashing.
- JWT access-token claims.
- Redis-backed refresh-session data and token blacklist.
- HttpOnly refresh cookie transport.
- Email verification service and repository.
- Resend in production; console sender in development.
- Auth middleware and typed authenticated context.

## Security requirements

- Server is authoritative for identity, account state, and authorization.
- Never trust a user ID supplied by the client to select a profile for authenticated operations.
- Never log passwords, verification codes, access tokens, refresh tokens, or provider secrets.
- Keep cookie create/refresh/clear attributes consistent.
- Review Secure, SameSite, Path, domain, expiry, and CORS behavior together for both local development and HTTPS production.
- Test token rotation, expired/invalid refresh credentials, logout, and concurrent refresh requests.

## Verified source follow-up

In server/src/transport/http/auth_cookies.rs, the create cookie uses SameSite=Strict, while the clear cookie uses SameSite=Lax. The create cookie does not set Secure although nearby comments describe a secure cookie. This mismatch should be resolved deliberately and tested; this document does not prescribe an unreviewed cookie policy.

## Open decisions

- Exact token/access lifetime and refresh-session policy.
- Multi-device session policy.
- Account recovery.
- Account deletion and credential revocation across all devices.
- Final age/registration policy.
