# Testing and Verification Strategy

## Current automated checks

### Backend

- Run cargo test from server/.
- Treat historical test counts as snapshots, not current status. Record the exact commit SHA and command result for each verification run.
- Add tests at the narrowest appropriate boundary: domain invariants, application behavior, HTTP authorization/contract, persistence/projection integration.

### Client

- npm run build from client/ builds the local plugin, runs vue-tsc -b, and runs Vite.
- The current package.json has no test, lint, or standalone type-check script.
- There is no frontend test suite documented in the repository.

### Native applications

- Android builds and device/emulator workflows require Android tooling.
- iOS builds require macOS and Xcode.
- A web/desktop client build is not a substitute for Android/iOS verification.

## Verification expectations for a feature PR

1. State the exact checks required for the changed paths.
2. Run focused tests while iterating.
3. Run the relevant full backend suite and client build before handoff when feasible.
4. Inspect CI logs, not only status badges.
5. Record failures already present on the base branch separately from regressions.
6. Record platform/device checks only when actually performed.
7. Include the tested commit SHA and commands in the PR description or handoff.

## GitHub Actions and local verification

This repository is public. Standard GitHub-hosted runner usage in public repositories is free and unlimited, so useful CI workflows do not consume the private-repository included-minute allowance.

- Add or update GitHub Actions workflows when they provide meaningful build, test, type-check or regression coverage. Keep workflows focused and avoid duplicate jobs.
- Use standard GitHub-hosted runners unless there is a demonstrated need for a larger runner. Larger runners are billable even for public repositories; artifact/cache storage has separate limits and billing.
- Local verification is still required for native permissions, camera/location behavior, Android/iOS device flows, and tests that depend on the developer's local database or hardware.
- When a check cannot run in CI or the available environment, leave it explicitly unverified and record the required owner-side check.
- Record the tested commit SHA, exact command/workflow, outcome and relevant environment limitation.
