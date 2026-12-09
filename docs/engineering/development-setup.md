# Development Setup

Follow the repository-specific detailed guides:
- [Root README](../../README.md)
- [Server README](../../server/README.md)
- [Client README](../../client/README.md)

## Prerequisites

- Docker Engine and Docker Compose v2.
- Rust toolchain supporting edition 2024.
- Node.js and npm.
- Cloudinary credentials for server startup and avatar upload.
- Resend API key for production email delivery.
- Android SDK/toolchain for Android development.
- macOS and Xcode for iOS development.

## Infrastructure

From the repository root, copy server/.env.example to server/.env and server/src/infrastructure/nominatim/.env.example to server/src/infrastructure/nominatim/.env. Configure local non-production values.

Start infrastructure using the Compose file at server/docker-compose.yml with server/.env.

The first Nominatim import can take considerable time and disk space. It is not required by current app API workflows.

Apply SQL migrations manually in filename order using a PostgreSQL client; there is currently no migration runner.

## Backend

From server/:
- cargo run
- cargo test

The API listens on port 8080. The current /health endpoint indicates process liveness only, not database/Redis readiness.

## Client

From client/:
- npm install
- npm run dev
- npm run build

The build command also builds the local location-settings plugin and runs vue-tsc -b before Vite.

## Secrets

- Copy example environment files locally.
- Use non-production credentials for development.
- Never commit populated .env files or paste credentials into issues, PRs, or agent prompts.
- Only expose non-secret configuration through VITE_* variables.
