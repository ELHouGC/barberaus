# Barberaus — Repository Instructions

## Project identity

Barberaus is a grooming product. The current release focuses on the client mobile application: account access, onboarding, a persistent client profile, avatar handling, and haircut preferences.

**V1 client platforms are Android and iOS only.** A future barber/shop management system is intended to support desktop and mobile, but its product scope and implementation architecture are not yet specified. Do not treat the existing desktop Tauri configuration as a V1 product requirement.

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

## Local verification policy

- Do not add GitHub Actions workflows or other CI automation by default. The product owner has explicitly chosen local verification to avoid consuming GitHub Actions minutes.
- The product owner runs the required checks locally. Ask for the exact commands and outcomes when the results are needed for a review or handoff.
- Do not report local checks as passed unless the product owner supplies the results or the checks were actually run in an available local environment.
- Revisit CI only if the product owner explicitly changes this decision.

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

V1 is a client onboarding/profile release for Android and iOS. Live barber discovery, barber/shop management, appointment booking, notifications, payment processing, and the future desktop/mobile management system are not automatically part of V1. Only include them when an approved task explicitly brings them into scope.

## Skills

Repository skills live under .agents/skills/. Use the relevant skill when its described workflow applies:
- barberaus-feature-workflow for end-to-end feature work and task handoff.
- rust-axum-backend for Rust/Axum server changes.
- vue-tauri-mobile for Vue/Tauri client and mobile integration work.
- cqrs-event-sourcing for aggregates, events, event stores, and projections.
- github-pr-handoff for preparing and handing off pull requests.

A skill supplements these instructions; it does not override product decisions, task scope, or the requirement for explicit merge approval.
