# 0140 — The board shows which agent works on each activity

Status: done
Phase: F1
Date: 2026-12-05

## Why

The owner runs many agent threads in T3 Code and keeps one Claude session as
an assistant that tracks them. That session holds the picture of what is
open, who is working on it and what waits on the owner, but the picture
lives in chat. The Workspace canvas was meant for exactly this. The CLI
(spec 0106) only reads activities and attaches files, so the assistant
cannot put the picture on the board.

The owner decided on 2026-12-05: the assistant creates the cards; the owner
archives them. ADR 0028 records where each piece of data lives.

## Non-goals

- Moving the canvas camera from the CLI ("focus"). A later step.
- Coxinha reading T3 Code by itself. The assistant session is the bridge;
  Coxinha makes no network call and knows nothing of T3's API.
- Changing the note schema. Agent data never enters a Markdown file.

## Design

### P1 Agent status (Memory layer)

- `<vault>/.coxinha/memory/agents.json`: `{ version: 1, revision, entries }`,
  one entry per note id: `status` (`todo`, `working`, `waiting`, `blocked`,
  `done`), `agent` (free text, up to 60 characters), `thread` (a
  `t3-thread://` or `t3code://` link), `threadTitle`, `pr` (an `https://`
  link), `note` (one line, up to 200 characters), `updatedAt`.
- Writes take `.coxinha/memory/agents.lock`, bump the revision and replace
  the file atomically. Links with any other scheme are refused.
- It is a suggestion layer: the card marks it as coming from the assistant
  and the owner can clear it; clearing never touches the note or the card.

### P2 CLI writes

- `activity add <title> [--area NAME] [--body TEXT] [status options]`
  creates the note through the app's storage, places a card in the area
  named NAME (created at the right of the board when missing) or below the
  board, and writes the status when given. Prints the note id.
- `activity set <id> [--status S] [--agent A] [--thread URL]
[--thread-title T] [--pr URL] [--note TEXT] [--area NAME]` updates the
  status entry, and moves the card when `--area` is given.
- `activity clear <id>` removes the status entry.
- `board` prints areas and cards with their status, for the assistant to
  read the picture back.
- `activities` gains each activity's status.
- Board writes use the same lock and revision check as the app; a revision
  conflict is retried once against the fresh board.

### P3 The canvas

- A card with a status entry shows a status chip, the agent, and buttons to
  open the thread in T3 Code and the PR. Links open through the backend,
  which checks the scheme again.
- "Waiting on you" cards stand out; a canvas island counts them and a click
  fits the view to them.
- The chip has a "Clear assistant status" button.
- The app checks the board and status revisions every 5 s while the
  Workspace or Today is open and reloads them when they changed and nothing
  is unsaved. Unsaved edits keep the existing conflict flow.

## Acceptance

1. `activity add` creates a note, a card in the named area (created if
   missing) and the status entry; `board` lists them. (Rust)
2. `activity set` updates fields and refuses unknown statuses and links with
   other schemes. (Rust)
3. `activity clear` removes only the entry; note and card stay. (Rust)
4. A board revision conflict during `activity add` is retried and leaves no
   duplicate card. (Rust)
5. The card shows chip, agent and links; waiting cards are counted on the
   canvas and the count fits the view. (UI)
6. A change made by the CLI appears in the open Workspace within 5 s without
   a restart, and never overwrites unsaved edits. (UI)
7. Clearing from the card removes the entry. (UI)
