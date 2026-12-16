# 0142 — Workspace as the home for meeting follow-up

Phase: F1

## Why

Opening Workspace should answer four questions at a glance. What needs my
decision? What is moving? What stalled? Where did the work come from?
A summary alone cannot answer these. Each commitment needs one editable
card, its source and the latest evidence of progress.

## Choose the opening view

The two mockups show the same fictional work. **Recommend B** for the first
visit each day. It puts decisions within one viewport, with the recording
on the left and current work on the right. Keep the same card identities
when opening a topic. Preserve manual positions and return to the previous
zoom and selection when navigating back.

| View | Best for | Trade-off |
| --- | --- | --- |
| [A. Topics](0142/topics.png) | Resuming work after a meeting. Each group holds recordings, actions and threads. | Finding all decisions takes a filter across groups. |
| [B. Decisions](0142/decisions.png) | Acting now. Show up to three decisions and the oldest stall, then a count for the rest. | Exploring quieter topics takes another click. |

### A. Topics

![Three topic groups on an infinite canvas, each connecting a meeting to a task and a thread](0142/topics.png)

### B. Decisions

![Two decisions between meeting clips and thread results, with a stalled item below](0142/decisions.png)

Use [Heptabase](https://heptabase.com/) as a reference for getting from
a card back to its source, [Muse, now Allume](https://allume.com/) for
opening nested boards, [Obsidian Canvas](https://obsidian.md/help/plugins/canvas)
for grouping and connecting notes, and [Milanote](https://help.milanote.com/en/articles/6978839-organizing-your-home-board)
for a home board with shortcuts to active projects.

## How work arrives

Keep [ADR 0028](../architecture/decisions/0028-assistant-status-on-the-board.md)
and [0140](0140-board-agent-threads.md). The existing assistant is the
only bridge. Workspace makes no network requests for this feature.

- On the recording computer, a single assistant job checks the CLI for newly
  finalized or corrected meetings every five minutes. Resume missed work
  on wake. A missing summary is valid. Check the transcript for the owner,
  action and time. Keep uncertain ownership out of the board. Split distinct
  conversations within one recording. A calendar title is insufficient.
- Every 30 minutes during the workday, read changed threads on both linked
  computers and check referenced reviews at the host. Never send messages,
  approve work or trigger a deployment. Show last successful check per
  source. An offline computer keeps its cursor and a visible stale label.
- No new provider or subscription. Poll metadata locally. Skip inference
  when nothing changed. Reuse existing summaries and send only necessary
  excerpts through the existing approved assistant path. For a ten-hour day,
  budget 20 thread checks plus one extraction per changed meeting. Batch
  deltas, meter tokens and show usage. Actual cost depends on the existing
  plan and excerpt length. On quota exhaustion, defer and show the backlog.

## One commitment, one card

Resolve explicit links first. Keep a private mapping of source identifiers
and transcript anchors to the card ID. Compare owner, topic, action and
deliverable before joining another source. Two outcomes in the same thread
can be separate cards. Send ambiguous matches to review without writing.
Reconcile against the full activity list, including off-board notes, before
creation. Serialize writes and recover a partial add by its recorded ID or
review it before retrying. Use CLI operations only. Replaying an event
must also preserve edits, cleared suggestions and archived cards.

| Display | Required evidence |
| --- | --- |
| Needs you | A current question, commitment or approval only the owner can resolve |
| Working | A relevant change, test or draft with a timestamp and a named thread |
| Waiting for someone | A specific external dependency and the last request |
| Done | The agreed outcome with a link or explicit owner confirmation |
| Unverified | Missing, conflicting or outdated evidence |

Read the latest user correction first. For code, verify the intended change,
target, merge and required checks on the relevant revision. For a rollout,
also verify the intended environment. A finished turn, a draft, a green
build alone or a merged design document cannot prove delivery. Reopen the
suggestion on a revert. Keep evidence in dismissible Memory.

## Keep the canvas readable

Show five active topics at most on entry. Collapse older meetings under
the topic. Reveal edges on focus. Use a next action as the title, never a
bare review number. Open the recording at the cited minute, the thread or
the review in one step. Flag work with no progress for three working days
unless it has a future follow-up date. Fold verified work after 48 hours.
Only the owner archives. Keep corrections, history and search available.
With no decisions, show active topics. Distinguish a clean inbox from a
source that has never synced. Provide a keyboard-accessible list equivalent.

## Migration and acceptance

1. Snapshot both previous views. Import topics first, then reconcile open
   tasks and owner comments by stable ID. Map every row to a card, an
   explicit exclusion or a review item. Keep historical work searchable.
2. Target January 4–10, 2027 for a seven-day comparison of counts, links
   and every owner decision against
   read-only exports. A single writer maintains Workspace. Target January 11, 2027 to retire the old
   views only after zero missing decisions and zero duplicate commitments.
   If reconciliation fails, pause the writer and resume the previous views
   from the snapshots with the intervening corrections.
3. Test in an isolated profile with a repeated meeting, a renamed card,
   two threads for one task, a disconnected machine, an interrupted write,
   a cleared suggestion and an archived task. A second pass creates zero
   cards or links. A failed check cannot advance a card to Done.

Defer direct integrations, external task write-back, automatic archiving
and a full timeline. The opening view requires a choice before implementation.
