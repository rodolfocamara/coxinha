# 0142 Recorder and encrypted OneDrive delivery

[0147](0147-personal-cloud.md) extends provider selection and permits a temporary loopback callback for sign-in.

Record away from the computer, including without a network. Keep the
[USB workflow](0141-android-recorder.md) and private originals. OneDrive is
the first optional transport. No account is necessary for local use.

## Acceptance

- The Android recorder uses the desktop mark, dark canvas and warm accent.
  A live waveform follows actual microphone samples, rests on pause and
  stops drawing off screen. Show elapsed time, title, controls and recent
  recordings with their individual delivery state. Support reduced motion.
- Both sides start local. Connect a dedicated public Microsoft application
  in desktop Settings, pair privately and authorize the same OneDrive on
  Android. Reject a different app folder. No calendar grant reuse, listener,
  telemetry or cloud transcription. Disconnect stops future transfers.
- Manual send works on saved or recovered recordings. Automatic mode only
  queues new completed recordings. Default to Wi-Fi. Allow mobile data by
  explicit choice. Persist the queue across process death and reboot.
- Encrypt title and audio before sending. Resume interrupted uploads from
  acknowledged ranges. Distinguish queued, uploading, awaiting desktop,
  confirmed and retry states. Never remove the original or a cloud copy.
- While running, the desktop polls the app folder, authenticates each
  recording, imports via the existing library and returns a receipt only
  after success. Busy workers retry. Replays create one meeting, including
  after USB import. Existing processing settings still apply.
- Test with synthetic audio, interrupted transport, wrong keys, corruption,
  truncation, receipt replay and an isolated library. Real provider consent,
  quota, device power policy and cross-device delivery need a manual check.
