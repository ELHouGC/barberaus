# Development Handoffs

## Canonical state files

- docs/delivery/project-status.md is the current evidence-based project snapshot.
- docs/delivery/next-task.md contains exactly one next actionable task.
- docs/delivery/roadmap.md contains the longer-term sequence.

Do not copy the full project status into every handoff or create multiple competing “next task” documents.

## When to create an archived handoff

Create a dated file under docs/handoffs/archive/ only when a session contains material context that is not captured in the canonical files, such as:
- A major investigation with rejected approaches.
- A significant product/architecture decision.
- A complex partial task that another session must resume.
- A blocker requiring explicit owner input.

Routine task completion should update the canonical status and next-task documents instead of generating another archive file.

## Handoff format

    # Handoff — YYYY-MM-DD
    ## Objective and scope
    ## Work completed
    ## Files/areas inspected or changed
    ## Decisions and rationale
    ## Verification evidence (commands, results, commit)
    ## Open questions and blockers
    ## Exact next action
    ## Related branch / PR / issue

Never include secrets, private user data, or raw credentials in handoff files.
