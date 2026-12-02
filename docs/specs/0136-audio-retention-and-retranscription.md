# 0136 — Audio kept for a set time, then removed; re-transcription from it

Status: in-progress
Phase: F1
Date: 2026-12-01

## Why

On 2026-11-30 and 2026-12-01 three meetings with the team in Israel lost
every Hebrew sentence: the live transcript runs Parakeet (25 European
languages, no Hebrew) and wrote the Hebrew speech as German, Swedish and
English fragments. The final transcript reuses those words (spec 0099), so
nothing in the app holds a usable version.

The raw tracks survived only because nothing ever removes them: the library
holds 52 GB of `mic.wav` and `output.wav` since October, with no limit and
no setting. That is both a storage problem and a privacy one (LGPD art. 6
III, data minimisation; art. 15 I, end of processing once its purpose is
met). The owner asked for the opposite guarantee too: the audio of a meeting
must stay for at least a week after it is processed, so a bad transcript can
be redone.

ADR 0026 records the change to ADR 0018, which said raw files are never
deleted.

## Non-goals

- Choosing the multilingual model. A separate research note compares the
  candidates on the Israel meetings; this spec only gives the re-run path.
- Re-running speaker separation or rewriting the published transcript in
  `meetings.db`. A re-transcription is a new file next to the meeting; the
  app's transcript and the owner's corrections stay as they are.
- Removing the manifest, the live transcript, summaries or any text. Only
  audio and the per-block timing journal go.
- Removing audio by hand from the UI. Deleting a whole meeting already
  exists on another branch.

## Design

### P1 Retention policy

- Setting `audio-retention.json` in the app data dir:
  `{ "enabled": true, "days": 7 }`. Days are 7 to 365; anything lower is
  raised to 7. With `enabled: false` audio is kept forever (the old
  behaviour). Ajustes › Armazenamento shows both.
- The clock starts when the app first sees a successful processing job for
  the meeting, not when it was recorded. A newer successful job (a retry or
  a re-run) restarts it. A meeting that was never processed successfully is
  never cleaned, so a failed run can always be retried.
- The first sweep after this ships only starts the clocks: nothing is
  removed until `days` after the new build first runs.
- The sweep runs in the library worker when it is idle (no capture, no
  processing, no live transcript running), at most once an hour. It skips a
  meeting whose capture is open or whose job is pending or running.
- It removes the manifest's tracks (`mic.wav`, `output.wav` or
  `imported.wav`) and `timing.jsonl`. `manifest.json` (with the tracks'
  SHA-256) and `outputs/` stay. State goes to
  `raw/<id>/outputs/audio-retention.json`, written only by the app:
  `{ processedJob, processedSeenAt, purgedAt, purgedBytes }`.

### P2 Keep one meeting's audio

- `raw/<id>/outputs/keep-audio.json` keeps that meeting's audio regardless of
  the policy. The app and the CLI both write it, so a keep can be set while
  the app runs; the sweep reads it again right before removing anything.
- Meeting detail shows when the audio will be removed, or that it was, and a
  "Keep audio" switch.

### P3 CLI

- `coxinha-cli audio <session-id>`: the recording id, its folder, each
  track's path, size, SHA-256, duration and whether it is still on disk, and
  the retention state (`keep`, `processedSeenAt`, `removeAfter`,
  `removedAt`).
- `coxinha-cli keep-audio <session-id> [--off]`.
- `coxinha-cli retranscribe <session-id> --model <ggml whisper>
  [--detect-model <small ggml>] [--vad-model <silero ggml>] [--languages
  pt,en,es,he | --language he] [--decode he] [--track mic|output|both]
  [--from h:mm:ss] [--to h:mm:ss] [--threads N] [--beam N] [--cpu]
  [--gpu-device N] [--dry-run]`: transcribes the raw tracks again with
  whisper.cpp and saves `retranscription-<languages>-<timestamp>.md` among
  the meeting's files. Nothing is written to `meetings.db`.
  - Windows: Silero VAD speech spans, joined while under 30 s; without
    `--vad-model`, fixed cuts at the quietest frame minus silent windows.
  - Language: per window, restricted to `--languages`, named by
    `--detect-model` (whisper base is enough, research note 2026-12-01) so
    the large encoder runs once per window; by the decoder without it.
  - `--decode he`: only windows detected as Hebrew go to the large model
    (the ivrit-ai fine-tune writes Portuguese in Hebrew letters, so it must
    never see other languages); every other line comes from the live
    transcript, marked `live`.
  - GPU through Vulkan when the build has the `vulkan` feature, falling back
    to the CPU; `--gpu-device` picks the discrete card on laptops that list
    the integrated one first. `--dry-run` reports timing without saving.
  - Decoding is greedy unless `--beam` asks for beam search.

## Acceptance criteria

- [x] A meeting whose processing succeeded loses its audio `days` after the
  app first saw that success, and keeps the manifest and outputs.
  (`store::retention` tests)
- [x] Never removed: a meeting without a successful job, one with a pending
  or running job, one with an open capture, one marked to keep, one the
  worker reports busy, and every meeting when retention is off.
  (`store::retention` tests)
- [x] A newer successful job restarts the clock; the first sweep removes
  nothing. (`store::retention` tests)
- [x] Backup, export and meeting detail work for a meeting whose audio was
  removed; processing and voice enrolment refuse it with a clear message.
  (`store::retention` tests; detail in `library::retention` tests and `AudioRetention` UI tests)
- [x] The policy is read with defaults, clamped to 7..365, and saved.
  (`library::retention` tests; Ajustes row in `AudioRetentionRows` tests)
- [x] `audio` and `keep-audio` report and change the state while the app
  holds the library lock. (`cli::audio_tests`)
- [x] Windows are cut at the quietest point, speech spans join under 30 s,
  silence is skipped, a language outside the allowed list is never chosen,
  and decoded windows replace the live lines under them. (`retranscribe` tests; output format in `cli::retranscribe` tests)
- [ ] Owner: the three Israel meetings re-transcribed with Hebrew text.
