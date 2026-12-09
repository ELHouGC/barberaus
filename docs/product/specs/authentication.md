# Specification — Authentication

**Status:** Current implementation documented; UX/policy details may require confirmation.

## Current API behavior

The existing server exposes signup, login, email verification, resend-verification, session refresh, and logout routes under the API version prefix.

The server README documents:
- Signup accepts email, password, full name, date of birth, and gender.
- Passwords are hashed using Argon2.
- Email verification codes are stored as hashes and have an expiry.
- Development email delivery uses a console adapter.
- Production email delivery uses Resend.
- Login rejects unverified accounts.
- Access tokens are JWTs.
- Refresh sessions are stored/managed through Redis.
- The refresh credential is transported using a cookie or supported refresh-token header.
- Logout blacklists the access token and terminates the Redis refresh session.

## Client behavior

The client README documents:
- Access token held in memory.
- Refresh attempt at startup.
- HttpOnly refresh cookie transport.
- Single-flight refresh for concurrent unauthorized requests, with a single retry.
- Local session state cleared on logout.

## Requirements for V1

- Server owns credential validation, account state, token creation, refresh rotation, and logout.
- Client must not store passwords or verification codes persistently.
- Authenticated requests must use the existing transport and server authorization middleware.
- Errors must not disclose whether a particular email/password combination exists.
- Session and cookie behavior must be consistent between create, refresh, and clear operations.
- Native Android/iOS networking and cookie behavior must be tested, not inferred from browser behavior.

## Known implementation follow-up

The current refresh-cookie helper sets SameSite=Strict when creating a cookie but SameSite=Lax when clearing it. The create cookie does not set Secure, while comments near the code describe it as secure. Resolve this deliberately with tests for development and production origins before release.

## Pending product/security decisions

- Final minimum-age and registration-field policy.
- Verification-code resend rate limits and UX.
- Session lifetime and refresh rotation policy.
- Device/session management expectations.
- Account recovery and account deletion flows.
