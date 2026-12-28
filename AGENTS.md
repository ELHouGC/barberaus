# Barberaus — Repository Instructions

## Project identity

Barberaus is a grooming-discovery platform designed for worldwide availability. The customer-facing application targets Android and iOS and supports client accounts, onboarding, profiles, haircut preferences, barber discovery and follows.

The approved B2 milestone is actively extending the backend with shops, branches, memberships, invitations, manager grants, ownership transfers, branch assignments, barber-selected mobile service areas and unified shop/mobile discovery. B2 implementation is tracked in [PR #25](https://github.com/ELHouGC/barberaus/pull/25). Its backend is not yet accepted: selected-shop tenant context and complete cross-tenant authorization, non-owner account deletion, notification delivery, and the B2 frontend integration remain outstanding.

The customer app's V1 distribution targets are **Android and iOS**. The barber/shop management experience is intended for desktop and mobile, with its frontend integration sequenced after B2 backend acceptance. Do not treat the existing desktop Tauri development shell as a V1 customer-app release requirement.

## Working principles

- Inspect the current source, Git state, and relevant tests before proposing or making changes. Documentation can lag behind implementation; report discrepancies rather than assuming either is automatically correct.
- Follow approved product scope and existing architectural boundaries. Do not invent business rules, fields, workflows, or acceptance criteria.
- Keep tasks focused. Avoid unrelated refactoring and future-release features in a V1 task.
- Prefer the smallest complete change that preserves existing behavior and can be tested.
- Do not introduce a new architectural pattern, dependency, persistence mechanism, or external service without explaining the need and its trade-offs.
- Never commit secrets, credentials, private user data, or real production configuration.
- Do not claim that tests, builds, device behavior, or deployment were verified unless the relevant command or check actually ran. Record the exact command, result, and commit when available.

## Documentation and project context

- Use docs/README.md as the documentation index.
- For a continuation, handoff, or milestone task, read docs/delivery/project-status.md and docs/delivery/next-task.md.
- Read only the product specification and architecture documents relevant to the task; do not load the entire documentation set for a trivial change.
- Treat project-status.md as the current project snapshot, next-task.md as the single next actionable task, and roadmap.md as the longer-term plan.
- Distinguish confirmed decisions, proposed designs, pending product decisions, implemented behavior, and verified behavior.
- Update the relevant specification when approved behavior changes. Update architecture documentation when a material boundary or design changes. Record significant approved architecture decisions as ADRs.

## CI and verification

- GitHub Actions is allowed and may be used when automated build, test, lint or regression checks materially improve confidence.
- This repository is public. Standard GitHub-hosted runners used by public repositories are free and unlimited; do not avoid useful CI because of standard runner-minute consumption.
- Prefer standard runner sizes. Larger hosted runners are billable even for public repositories, and artifact/cache storage has separate limits and billing rules. Do not select paid infrastructure without explicit approval.
- Keep workflows focused: avoid duplicate jobs, unnecessary matrix expansion and unrelated automation.
- Local verification remains necessary for device-specific behavior, native permissions, camera/location flows and manual acceptance. CI does not substitute for Android/iOS device testing.
- Do not claim tests, builds, device behavior or deployment were verified unless the relevant check actually ran. Record the exact command, result, tested commit and platform when available.

## Engineering workflow

1. Establish the task objective, scope, non-goals, and acceptance criteria.
2. Inspect the relevant implementation and identify affected layers and platform implications.
3. Implement on a focused feature branch; do not work directly on main.
4. Add or update tests for changed behavior and regression risks.
5. Run relevant checks and inspect the results. If a check cannot be run, state why and what remains unverified.
6. Open a focused pull request with a summary, scope, test evidence, and known limitations.
7. Update the delivery documents when the task changes project state or the next task.
8. **Do not merge a pull request without Ahmed's explicit approval.**

## Scope protection

The customer-facing V1 remains an Android/iOS client application. The separately approved B2 milestone covers shop/branch backend workflows, memberships and manager authority, branch assignments, mobile service areas, unified discovery, notification inbox foundations, and the remaining tenant-context/security work tracked in PR #25.

Keep implementation within the active approved milestone. Complete B2 backend acceptance before its frontend integration pass, then proceed to B3 service catalogue, B4 availability/schedules and B5 booking in that order. Do not start deferred payments, cancellations, reviews, analytics, Backoffice or community-sharing work without an approved task.

## Skills

Repository skills live under .agents/skills/. Use the relevant skill when its described workflow applies:
- barberaus-feature-workflow for end-to-end feature work and task handoff.
- rust-axum-backend for Rust/Axum server changes.
- vue-tauri-mobile for Vue/Tauri client and mobile integration work.
- cqrs-event-sourcing for aggregates, events, event stores, and projections.
- github-pr-handoff for preparing and handing off pull requests.

A skill supplements these instructions; it does not override product decisions, task scope, or the requirement for explicit merge approval.
