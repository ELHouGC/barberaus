# Deployment and Release Readiness

## Current known state

The repository documents local Docker Compose services for PostGIS, Redis, and Nominatim. The Rust API is started separately. Client Vite development/build is local.

No production deployment workflow or GitHub Actions CI workflow was present in the inspected baseline.

## Production items to decide and implement

- Hosting environment and supported deployment topology.
- Production PostgreSQL/PostGIS and Redis provisioning.
- Secret storage and rotation.
- API domain, HTTPS, and production CORS origins.
- Refresh-cookie attributes appropriate for production and native clients.
- Resend sender/domain configuration.
- Cloudinary production configuration and upload restrictions.
- Database migration execution and recovery plan.
- Backups and restore drills.
- Logs, metrics, error monitoring, and alerting.
- Liveness and readiness checks.
- Android/iOS signing, app identifiers, release channels, and store distribution.
- Privacy policy, support process, and release notes.

## Platform boundary

V1 release verification must cover Android and iOS. Desktop and mobile are the intended future platforms for the separate barber/shop management system; do not infer its deployment architecture from the current client shell.

This document is a readiness checklist, not evidence that production infrastructure exists.
