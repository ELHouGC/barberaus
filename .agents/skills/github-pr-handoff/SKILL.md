---
name: github-pr-handoff
description: Use when preparing a Barberaus branch, commit, pull request, review handoff, or session continuation.
---

# GitHub Pull Request and Handoff Workflow

## Before branching

- Inspect current branch, working tree, base branch head, and open related PRs.
- Confirm no existing branch/PR already owns the task.
- Keep one logical task per branch and PR.

## Pull request

Include:
- Problem and intended user outcome.
- Scope and explicit non-goals.
- Important implementation/design notes.
- Exact tests/builds run and their outcomes.
- Known failures and limitations.
- Documentation updates and follow-up.

Do not claim CI passed without inspecting the relevant run.

## Review and merge

- Respond to review feedback with focused changes.
- Re-check the final diff and CI after updates.
- Do not force-push or resolve conflicts by discarding unrelated work.
- **Never merge without the product owner's explicit approval.**

## Handoff

Update the canonical project status and next task. Archive a dated handoff only when it contains material context that the canonical files do not capture. Never include credentials or private user data.
