# Spec 0150: Verified library backup on Linux

Extends [0016](0016-backup-and-export.md) to the hybrid meeting library
in [ADR 0018](../architecture/decisions/0018-meeting-library-and-identity.md).
See [ADR 0032](../architecture/decisions/0032-verified-backup.md).

## Acceptance

- A user timer runs the standalone Coxinha backup command with the desktop
  open or closed. Refuse active capture, changing sources or missing stores.
  Never pause capture or require a desktop restart.
- Back up the closed library, both canonical SQLite databases including WAL
  transactions, notes, board, metadata, note index and app preferences.
  Snapshot the optional SQLite stores online too. Exclude OS credentials,
  browser caches, runtime locks, the recorder socket, builds and logs.
  An idle recorder can keep its socket open. Reject other unexpected links
  and special files.
- Keep one verified local generation including remaining audio. Use copy on
  write when available. Only rotate after a successful isolated restore,
  matching file hashes, SQLite integrity checks and meeting counts.
- A separate weekly job encrypts a fresh snapshot on an explicitly mounted
  destination. With audio enabled, restore the complete local file set
  without filtering by extension. Keep two verified generations.
  Skip an absent mount without creating a local substitute.
- Restore into a new directory only. Reject damage, unexpected paths and
  links. Report counts without titles, identities or note contents.
- Provide disposable build scratch space outside persistent state. Preserve
  existing staging, rollback copies, logs and the live profile.
