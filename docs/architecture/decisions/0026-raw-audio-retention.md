# ADR-0026: Raw meeting audio has a retention period

- Date: 2026-12-01
- Status: Accepted (requested by the owner on 2026-12-01 with spec 0136)
- Amends ADR-0018 ("raw and manifest are immutable artefacts"; CLAUDE.md
  "Never delete these as cache").

## Context

ADR-0018 made the raw tracks immutable and never deleted, so processing
could always be verified and re-run. In practice that kept every minute of
every call, 52 GB in six weeks, with third parties' voices in it and no
end date. LGPD asks for the opposite by default: keep personal data only
while its purpose needs it (art. 6 III, art. 15 I). The purpose of the raw
audio is to produce and, when needed, redo the transcript. The owner set
the minimum window at seven days after processing.

## Decision

The audio tracks of a processed meeting are removed after a configurable
retention period; the manifest, its hashes and every derived text stay.

1. Default on, seven days, range 7 to 365; off keeps everything forever.
2. The period starts when the app first sees a successful processing job
   for the meeting, and restarts with a newer one. Unprocessed or failed
   meetings are never cleaned.
3. A per-meeting keep flag overrides the policy.
4. Only the library worker removes audio, while idle, never during a
   capture, a job or a live transcript of that meeting.
5. Retention state lives in `raw/<id>/outputs/` as two small JSON files, not
   in `meetings.db`. The CLI must set the keep flag while the app holds the
   library lock, and a schema bump would make an older build refuse the
   database after a rollback.

## Consequences

- **+** Bounded disk use and a stated end of processing for third-party voices.
- **+** A bad transcript can be redone for a week by default, longer on demand.
- **−** After removal a meeting cannot be reprocessed, re-diarised or used for
  voice enrolment; those paths say so instead of failing on a missing file.
- **−** `manifest.json` still lists tracks that are gone; readers check
  `outputs/audio-retention.json` before trusting the files.
- **−** The first sweep after an upgrade starts every clock, so the old
  backlog is only removed seven days later.
