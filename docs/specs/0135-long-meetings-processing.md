# 0135 — Meetings up to eight hours get speaker separation

Status: in-progress
Phase: F1
Date: 2026-11-29

## Why

Processing refused every track longer than two hours. The message was "Track
is empty or exceeds configured bounded-memory duration", and
`maximum_duration_seconds` was capped at 7200. Eight of the owner's meetings,
from 134 to 356 minutes, were left without speaker names and without a final
transcript. Once an automatic run of the current engine has failed, the
backlog leaves the meeting to the owner, so they were never redone.

## Non-goals

- Chunked processing. It is only worth doing if memory becomes the limit.
- Imported WAV files keep their two-hour limit (`capture/imported.rs`).
- A new engine version. Bumping it would redo every meeting and drop the
  owner's corrections, which are tied to the job that produced each segment.

## Design

- `speech::MAX_DURATION_SECONDS` is eight hours. A track is held in memory at
  16 kHz f32, about 230 MB per hour, so eight hours stays under 2 GB per track.
  Validation and the automatic processing config both use it.
- Separate errors, "Track is empty" and `speech::TOO_LONG`, replace the
  combined message.
- The backlog redoes, once, a meeting whose latest automatic run failed with
  the message from before 0135 (`TOO_LONG_BEFORE_0135`). The new config gives
  the run a new job. A run that fails again reports one of the new messages, so
  it is not retried.

## Acceptance

- [x] Only runs refused with the old message are retried (`backlog` tests).
- [ ] Owner: the eight long meetings show speaker names after the backlog runs.
