# 0143 Recorder notes

Capture personal Markdown alongside a room recording. Use the existing
[offline recorder](0141-android-recorder.md), [encrypted delivery](0142-recorder-transfer.md)
and desktop session note. Keep a single immutable handoff per recording.

## Acceptance

- Type offline while recording or paused. Insert the current audio time
  on demand. Pauses do not advance the timestamp. Limit input to 8,192
  UTF-16 units. Save privately as the user types and indicate save errors.
- Recover saved text with the audio after process death. Stop freezes the
  phone copy for export and automatic delivery. Read it in the recording
  list and continue editing the personal note on the desktop.
- Include the text in the same checksummed WAV. USB exports contain readable
  text. OneDrive encrypts it with the audio. No separate upload or account.
- Import audio and reserve the personal note in one transaction. Publish
  through normal Markdown storage before a desktop receipt. On retry
  recover pending publication without overwriting edits or duplicating notes.
- Test multi-line Unicode, timestamps, corruption, interrupted capture and
  transfer, repeated import and edited notes. Keep previous recordings
  readable and do not create empty notes.
