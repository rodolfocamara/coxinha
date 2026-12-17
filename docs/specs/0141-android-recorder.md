# 0141 Android microphone recorder

The baseline below describes USB. [0142](0142-recorder-transfer.md) adds an
optional title, an offline default and opt-in encrypted delivery.

Record a room offline on Android 12 or newer. Start from a visible activity
with microphone permission and an ongoing notification. Give the recording
a title before starting. Pause, resume, stop, list and export from one screen.
Capture mono 48 kHz PCM16 for up to two hours (691 MB plus a second copy
at export). No phone transcription, accounts, telemetry, cloud or listener.
This does not record calls.

## Acceptance

- Locking the screen leaves capture running. Verify two hours on hardware,
  including battery limits, duration and audible samples near both ends.
- Pause, call mode or silenced capture releases the microphone. Resume only
  on explicit action. A killed process leaves complete PCM frames available
  for export on next launch. No automatic restart or deletion.
- Export publishes a closed WAV in Download/Coxinha. Copy over USB and
  select it in Import audio. A published export is shared storage, not a
  receipt. Keep the private original even after successful import.
- Incomplete or damaged transfers cannot create meetings. Retry a partial
  desktop import with the same file to continue from the saved prefix.
  A file manager may need to repeat its own USB copy.
- A verified recording opens one meeting dated at capture, even on retry
  under another filename. Reuse the idle transcription and summary queues
  with the desktop's installed models and opt-in settings. Ordinary WAV
  imports keep their existing semantics. Use synthetic data in isolated tests.
