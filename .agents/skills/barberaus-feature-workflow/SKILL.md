---
name: barberaus-feature-workflow
description: Use when planning, implementing, or handing off a Barberaus feature or milestone. Guides scoped work from current status and relevant specifications through source inspection, tests, pull request, and delivery-document updates.
---

# Barberaus Feature Workflow

## 1. Establish task context

- For a continuation or milestone task, read docs/delivery/project-status.md and docs/delivery/next-task.md.
- Read the relevant product specification and only the architecture documents needed for the affected area.
- Check the current branch, working tree, recent commits, relevant PRs, and actual source.
- Treat the source and tests as evidence; report stale documentation.

## 2. Define the work

Before changing files, identify:
- User-visible outcome.
- In-scope and explicitly out-of-scope behavior.
- Existing behavior that must remain compatible.
- Data/API/platform implications.
- Acceptance criteria and verification commands.

If a required business rule is not confirmed, stop at that decision boundary and ask the product owner instead of inventing a rule.

## 3. Implement

- Use a focused branch and small, reviewable changes.
- Preserve existing transport/application/domain/infrastructure boundaries.
- Reuse existing client stores, API transport, DTOs, and components where appropriate.
- Avoid unrelated refactoring, broad dependency changes, and future-release scope.
- Add regression tests for the behavior and relevant failure/authorization cases.

## 4. Verify

- Run focused checks during implementation.
- Run the relevant backend test suite and client build before handoff when feasible.
- Check Android/iOS behavior when the task affects native behavior and toolchains are available.
- Inspect CI logs and record exact results and commit.
- Never report a check as passed if it was not run.

## 5. Deliver

- Open a focused PR with purpose, scope, exclusions, test evidence, and known limitations.
- Update the relevant specification and architecture documentation if behavior/design changed.
- Update project-status.md and set one clear next-task.md.
- Do not merge without the product owner's explicit approval.
