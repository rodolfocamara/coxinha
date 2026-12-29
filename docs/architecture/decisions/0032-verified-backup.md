# ADR 0032: Verified backups outside the desktop process

## Context

A vault-only archive misses canonical meetings and confirmed speaker profiles.
Copying open SQLite files can miss committed writes. Building a full second
audio library every night can exhaust a small disk.

## Decision

Use an opt-in Linux companion command and persistent user timers. SQLite
online backups and a stable source inventory capture a quiet interval without
taking the recorder lock. Retry if the library changes. Clone closed files
with copy on write where supported. Keep independent inodes.

Local rotation keeps a single restored and checked generation. An optional
mounted destination gets two independently recoverable age archives. Exclude
recording audio there unless explicitly requested. Keep the recovery key
separate from the archives. Restore only to an unused path.

## Consequences

Recovery also works when the desktop cannot start. A local clone shares
the disk failure domain. Retention of a backup can extend the lifetime of
audio past live retention (ADR 0026) until the next successful rotation.
The desktop still owns live retention. Existing state directories have
unknown provenance and cannot be garbage collected by name or age.
The Linux schedule is independent of future desktop and Windows controls.
