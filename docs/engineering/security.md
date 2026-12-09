# Security Engineering Notes

## Current security foundations

- Argon2 password hashing.
- Hashed, expiring email verification codes.
- JWT access tokens.
- Redis-backed refresh sessions and token revocation.
- Auth middleware and authenticated context.
- HttpOnly refresh cookie transport.
- Server-generated, user-folder-scoped Cloudinary upload signatures.
- Server validation of uploaded media URL ownership.
- Explicit CORS origin list in the current server configuration.

These foundations do not by themselves establish production security.

## Verified follow-ups

- Refresh-cookie create/clear attributes differ (SameSite=Strict versus SameSite=Lax).
- Refresh-cookie creation currently omits Secure despite nearby comments describing a secure cookie.
- Production CORS origins need deliberate configuration; current origins are local development origins.
- /health is liveness-only; production readiness should separately assess dependencies.
- Rate limiting/abuse protection is not established by the current API documentation.

## Required engineering behavior

- Validate authorization and ownership on the server.
- Never trust client-supplied owner IDs for profile writes/reads.
- Keep provider credentials and signing secrets server-side.
- Avoid logging credentials, tokens, verification codes, or private profile data.
- Validate uploads and provider URLs server-side.
- Test cookie, CORS, refresh, logout, and error behavior in the target mobile environment.
- Review dependencies and runtime configuration before public release.

## Product/privacy decisions still required

- Privacy policy and lawful basis for personal-data collection.
- Data retention and account deletion.
- Profile visibility.
- Age/guardian policy.
- Location consent, precision, storage, and deletion.
