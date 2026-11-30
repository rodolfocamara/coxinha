# 0134 — CLI reads the live transcript, filters lines, prints local time

Status: in-progress
Phase: F1
Date: 2026-11-29

## Why

Agents answer "what did we say about X yesterday" through `Coxinha cli`
(spec 0106). On the owner's library, every recording longer than two hours
fails final processing ("Track is empty or exceeds configured bounded-memory
duration", `maximum_duration_seconds` 7200), so `meeting` returned
`hasTranscript:false` and `search` never matched those meetings. The live
transcript (spec 0097) was on disk the whole time. Agents also dumped
50k-character transcripts to find one topic and converted UTC times by hand,
getting the day or hour wrong.

## Non-goals

- Fixing long-meeting processing. That is a separate change: either raise the
  limit or process in chunks.
- Changing the app's universal search payload (spec 0122). It keeps the stored
  instants.

## Design

### P1 Live fallback

- A meeting's transcript is the latest successful run's named lines; if there is
  none, it is the live transcript (`raw/<meeting>/outputs/live/transcript.jsonl`,
  read with `live::read_transcript`), labelled `mic` (the owner) and `output`
  (everyone else), as the final run's anonymous speakers are.
- `meeting` returns `transcriptSource` (`final`, `live` or null),
  `transcriptLines`, `processingError` (the latest job's error when it
  failed) and `durationMin`. `hasTranscript` is true for either source.
- `meetings` adds `transcriptSource` and `durationMin` per meeting.
- `search` (and with it the universal search) matches live transcripts too.

### P2 Only the lines asked for

- `meeting <id> --grep 'a|b' [--context N]` returns the lines that contain any
  term, with case and accents ignored as in `fold`, plus N lines on each side.
  Separate groups are joined by a `…` line. `matches` counts the matching
  lines.
- `--from` and `--to` (`mm:ss`, where minutes may pass 59 as the transcript
  prints them, or `h:mm:ss`) cut a time window. They combine with `--grep`.

### P3 Local time

- `startsAt` and `endsAt` in `meetings`, `meeting` and `search` are RFC 3339 in
  local time with the offset (`2026-11-29T10:00:00-03:00`).

## Acceptance

- [x] Live fallback in `meeting`, `meetings` and `search`, with the failed
      job's error. The final run still wins (`cli::tests`).
- [x] Grep with terms, context, gaps and a time window. Bad clocks and counts
      fail (`cli::tests`).
- [x] Local times with offset in the three commands (`cli::tests`).
- [ ] Owner: an agent finds what was said in a meeting longer than two hours.
