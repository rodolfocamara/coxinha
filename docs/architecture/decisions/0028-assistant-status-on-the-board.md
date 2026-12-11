# ADR-0028: The assistant's status on the board is Memory; its cards are Knowledge

- **Date:** 2026-12-05
- **Status:** Accepted

## Context

Spec 0140 lets the owner's assistant session (an agent in T3 Code) put
activities on the Workspace board and tell which agent or thread works on
each one. Two kinds of data come from it:

- The activity itself: a title, a body, a place on the board. The owner
  decided the assistant creates these and the owner archives them.
- Who works on it now, in which thread, with which PR, and whether it waits
  on the owner. This changes by the hour and comes from T3 Code, not from
  anything the owner wrote.

ADR-0015 keeps AI-derived data out of Knowledge and labels it as
suggestion. ADR-0018 keeps notes as plain Markdown with a rebuildable index.

## Decision

1. Cards the assistant creates are ordinary notes and board items
   (Knowledge). The assistant writes them only through the app's storage
   and board rules (same lock, revision check and validation), as the
   owner's delegate. The owner edits or archives them like any other note.
2. Agent status is Memory: `.coxinha/memory/agents.json`, keyed by note id,
   each entry linked to its source thread. It never enters a Markdown file
   or `board.json`. The UI labels it as coming from the assistant and the
   owner can clear any entry. Losing the file loses no Knowledge; the
   assistant rebuilds it from T3 Code.
3. Links in Memory are limited to `t3-thread://`, `t3code://` and `https://`,
   checked on write and again before opening.
4. Coxinha makes no network call for this. The assistant session is the only
   bridge to T3 Code (F1 zero-network invariant).

## Consequences

- **+** The board shows the live picture without a schema change; any
  Markdown editor still opens every note.
- **+** A wrong status is one click to clear and never pollutes a note.
- **−** Two writers (app and CLI) share the board; the revision check makes
  a concurrent write fail, so the CLI retries once and the app reloads.
- **−** The picture is only as fresh as the assistant's last sync.
