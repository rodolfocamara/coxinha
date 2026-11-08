# 0083 — Local meeting detection

Status: implemented (real-call acceptance pending)
Phase: Desktop capture

## Why

The installed Linux app does not detect calls: the legacy detector returns an
empty list. A user joining Teams must remember to open capture manually.

## Contract

- Linux polls Pulse/PipeWire stream metadata every three seconds. No audio
  samples, window titles, browser URLs, calendar access, or network requests.
- Every candidate requires an active playback stream from the same process
  and recognized executable. Microphone input alone never qualifies, even with
  communications/WebRTC metadata, so dictation without a return channel is ignored.
- Candidates need simultaneous input/output or communications/WebRTC metadata
  on their output stream (including calls with the microphone muted). Paused
  playback and another process's playback do not provide a return channel.
- Browsers are labelled by browser, never falsely identified as Teams. Lobby
  and device checks with both streams can still produce a possible-call hint.
  Detection checks stream metadata, not audible speech or a second speaker.
- Two consecutive observations establish an episode. Four successful absent
  observations end it. Errors preserve episode identity and are reported; they
  never cause a new notification. A later call in the same process can notify.
- One desktop notification per episode plus a persistent, dismissible in-app
  reminder. No focus stealing and no recording on detection. A user action opens
  a preparation dialog to select an existing session or create a new one, then
  navigates to its recording controls. Capture still requires explicit Start.
- A local persisted Settings toggle controls detection. Default on per user
  request. The backend also enables detection when persisted automatic recording
  is on (spec 0097, ADR 0023); browser preview never polls.
  Disable cancels publication of in-flight observations. Unsupported platforms
  explicitly report unsupported rather than claim detection.
- Calls already being recorded do not show an in-app reminder. Native
  notifications are metadata-only reminders, not an assertion of capture state.
- Poll commands have bounded stdout and deadlines, kill/reap on timeout. Shutdown
  cancels the detector before process exit; detection creates no durable records.

## Non-goals

Bots, Teams/Graph integration, automatic calendar matching, participant
identification, and Windows detection implementation. Automatic recording and
stopping belong to specs 0097 and 0118, respectively.

## Validation

Synthetic Pulse metadata, lifecycle debounce/error/reentry tests; frontend
settings/dismissal/explicit prepare tests; private native Pulse server and
notification service. Real Teams/web-client acceptance remains separate.

On 2026-11-08, the installed Handy recorded for 12.3 seconds and was cancelled
before pasting. Twelve Pulse snapshots showed an active input named
`cpal-pulseaudio-<pid>` without process metadata and no playback stream. Both the
previous and corrected classifiers ignore this input before evaluating call
evidence. This is a compatibility check, not proof that the original alert was
fixed; the application responsible for that alert remains unidentified.

A second run with native corrected Coxinha confirmed eleven post-startup Handy
input samples, zero detected-call log entries and no new raw recording entries.
The compact missing-metadata test includes the observed Handy row. Synthetic
microphone-only phone/WebRTC streams from recognized applications distinguish
the regression: they detect calls before the fix and are rejected after it.
Real Teams/Meet acceptance with a muted microphone and more than a minute of
remote silence remains pending. Stream presence does not establish a second
speaker: playback plus dictation in the same browser can still look like a call.

## Simplification contract (2026-11-08)

- Detection preference lives in backend `auto-record.json`, alongside automatic
  recording. Disabling detection atomically disables automatic recording; enabling
  automatic recording enables detection. Failed persistence changes neither.
  Recording preferences use partial updates; omitted fields are preserved and
  an explicit null device clears its selection, preventing stale device updates
  from changing the automatic-recording switch.
- An existing localStorage preference migrates once. The UI keeps a compatibility
  mirror for older binaries; it is ignored by the new backend after migration. Detection waits for this
  initialization on legacy profiles; later starts use only the backend setting.
- Detector status is the only active-call list. The unused AppState copy and
  `get_active_calls` IPC are removed; shipped UI uses `call_detection_status`.
- Follow policy owns ended/silent-call prompts for all followed calls. The UI
  renders backend status and sends acknowledge/follow actions without a second
  call-lifecycle state machine. Reconnects compare process identity; debounce
  warmup is not end evidence, and poll errors preserve acknowledged endings. Silence still asks after two minutes, pause and
  acknowledgement reset its clock, and detection failures invalidate evidence.

## References

Fireflies desktop detects a call then offers a recording action:
https://guide.fireflies.ai/articles/6666374717-how-to-record-meetings-without-a-bot-on-the-fireflies-desktop-app
Pulse stream metadata keys:
https://www.freedesktop.org/software/pulseaudio/doxygen/proplist_8h.html
