# Testing and Verification Strategy

## Current automated checks

### Backend

- Run cargo test from server/.
- The root README reports 36 tests passing and one style-preference projection test failing at the time it was documented. This status must be reproduced against the commit being changed.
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

## Local verification policy

The product owner has explicitly chosen not to use GitHub Actions CI in order to conserve Actions minutes. Developers run the required checks locally and provide the exact commands and outcomes for review/handoff.

- Do not create or enable GitHub Actions workflows unless the product owner explicitly changes this decision.
- When Codex cannot run a check locally, leave it unverified and request the owner's local result.
- Record the tested commit SHA, exact command, outcome, and any relevant environment limitation.
