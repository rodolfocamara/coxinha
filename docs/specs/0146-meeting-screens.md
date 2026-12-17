# 0146 Recorder meeting screens

Separate browsing from the active meeting in the Android recorder.
Keep the existing offline capture, note and delivery formats. Calendar and
attendee data are outside this version.

## Acceptance

- Open on date-grouped history. Show a useful empty state and a persistent
  new recording action. Opening a saved row shows only that meeting, with
  local playback, duration, notes, transfer state, USB export and configured
  delivery. Valid note timestamps seek to the matching audio without
  auto-playing it. Interrupted recordings stay discoverable.
- A new meeting accepts an optional title before recording. Keep the
  recording status, time, signal, pause/resume and stop outside the scrolling
  note editor. Timestamp notes while paused or recording. Respect keyboard
  and system insets. Back never ends capture or starts a second recording.
- Return to the active meeting from history or its notification. On stop,
  show its saved detail. Playback stops when leaving that meeting or the app.
  Preserve the draft and selected meeting across rotation.
- Verify history, recording, background recovery, notes, saved detail,
  playback, export and replay on an isolated emulator with synthetic data.
