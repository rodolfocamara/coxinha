# 0145 Independent recording during desktop updates

Phase F1.5. See [ADR 0031](../architecture/decisions/0031-independent-recorder.md).

On Linux, replacing the desktop during a meeting must preserve the original
microphone and output streams, the elapsed clock, pause state and meeting.
The user installs one executable and manages no extra service.

- Start capture only through the existing manual and opt-in automatic paths.
- A compatible desktop can save and leave for an update. The next launch
  shows the same recording and can pause, resume and stop it. Closing the
  window still hides it. Explicit Quit still finishes the meeting.
- A desktop crash must allow the same reconnection. Bound unattended capture
  if the desktop never returns. Never start a replacement recording on startup.
- Recovery cannot repair a live writer's files. A dead writer still gets
  normal orphan recovery. Reject incompatible handoffs.
- Verify both tracks with synthetic, sequential samples across a desktop
  process replacement, including pause, and verify the normal shutdown path.

No automatic downloads, database migration, permanent daemon or remote API.
The first upgrade from a build without this protocol requires idle capture.

## Local update

For a running Linux user service, run
`scripts/update-linux.sh /path/to/verified/coxinha [unit.service]` in the
same desktop session. Use it only for a compatible binary with unchanged
libraries and data formats. It stages the executable, checks both protocol
versions, saves the UI, swaps the file and starts the service. The previous
binary stays beside the new one. To roll back, pass that file to the same
script. A canceled save leaves the current binary in place.

The recorder stops as interrupted after 90 seconds without a desktop.
If the service fails to restart, reopen the compatible desktop immediately.
This does not protect against power loss, logout or a failed audio source.
