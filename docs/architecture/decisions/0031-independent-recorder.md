# ADR 0031: Give each Linux recording a temporary process

- Date: 2026-12-16
- Status: Proposed

## Context

An update or window process failure used to take the audio pipes with it.
ADR 0022 assumed the previous writer had died whenever the library opened.

## Decision

Run the same executable in a headless mode for one recording. It owns the
two source processes, files, meters and monotonic clock. On a managed Linux
desktop a transient user scope keeps the recorder outside the UI service's
lifetime. The UI remains the only database writer. It reserves the meeting
before capture, commits the terminal state and resumes live transcription
from local checkpoints after reconnecting.

Use a private, versioned Unix socket and a profile writer lock. The child
must hold the lock before the UI authorizes a start. Reopen checks ownership
before orphan repair. An unavailable owner is never evidence of a dead
writer while the lock is held. Losing the UI for 90 seconds ends capture
as interrupted, including when paused. The next open reconciles the manifest.

Keep the existing save handshake. Only an explicit update handoff can
detach the UI. Quit still finalizes capture. A new recording always uses
the newly launched executable. This amends ADRs 0020, 0022 and 0025.

## Consequences

There is no always-on daemon, installation step or network listener.
A desktop restart can temporarily delay transcription. Rollbacks to older
builds that lack the writer check and incompatible schema changes must wait
for idle. A recorder crash or logout can still interrupt a meeting.
