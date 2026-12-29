# Back up Coxinha on Linux

The companion runs independently of the desktop. It needs Python 3.11+,
GNU coreutils and a systemd user session. Install age and age-keygen for
encrypted removable or network storage. Run as the profile owner.

## What to protect

| Location under the profile | Policy |
| --- | --- |
| `data/br.dev.coxinha.app/meeting-library` | Both canonical SQLite stores, private profiles, manifests, remaining audio, transcripts, corrections, retention state and outputs |
| `vault` | Markdown, attachments, Workspace, links, memory, configuration and the SQLite note index |
| Other app data | Preferences, app local storage, calendar cache, delivery marker and week context |
| Recorder socket, locks, logs, browser caches, cookies and OS keyring | Excluded. Sign in again after migration. |
| Build directories, previous executables and application state | Outside the profile. Never target these with backup retention. |

Use the directory containing both `data` and `vault` as the profile.
The default is `~/.local/share/coxinha`. Override it with `--profile`
or `COXINHA_BACKUP_PROFILE` in the timer settings.
Check the launcher's paths first. A split layout needs separate protection.
Do not remove a state directory to make room. It can contain an active log,
an older live profile, recovery tools or the only working rollback build.
For new Linux build scratch run `scripts/stage-linux.sh COMMAND ...`.
Use `$COXINHA_STAGE` or `$TMPDIR` for disposable files only. Publish and
check the deliverable elsewhere before the command exits. Scratch is removed
even on failure. Existing state and installed binaries stay untouched.

## Local copy

```sh
scripts/install-backup-linux.sh
systemctl --user start coxinha-backup@daily.service
systemctl --user enable --now coxinha-backup-daily.timer
```

At 03:30 local time the service publishes one private generation under
`~/.local/share/coxinha-backups/latest`. It uses SQLite online backup,
checks for changes across all databases and files, then restores the
candidate into an isolated directory. A successful check covers every
SQLite integrity check, the meeting count and every file digest. A
recording, changing data or missing stores abort the run. A lower meeting
count or disappearance of the board or raw directory blocks rotation.
After an intentional reduction, retain the old backup separately and
start a new backup root with `COXINHA_BACKUP_ROOT` after checking the source.

The backup shares disk blocks where possible. Without reflinks allow room
for two additional full copies while verifying. Even on copy-on-write
storage a snapshot retains blocks removed from the live profile until
the next successful rotation. Local backups share the same disk failure
domain. Protect the disk and restrict access to its user account.

## Optional weekly archive

Generate an identity once. **Keep a separate, protected recovery copy
off the computer before relying on this backup.** Never put the private
identity beside the archives. Losing it makes them unrecoverable.

```sh
umask 077
mkdir -p ~/.config/coxinha-backup
age-keygen -o ~/.config/coxinha-backup/identity
cat > ~/.config/coxinha-backup/settings <<'SETTINGS'
COXINHA_BACKUP_MOUNT=/mnt/backup
COXINHA_BACKUP_FOLDER=archives/coxinha
COXINHA_BACKUP_AUDIO=1
SETTINGS
systemctl --user start coxinha-backup@weekly.service
systemctl --user enable --now coxinha-backup-weekly.timer
```

Set the exact Linux mount point and a dedicated relative directory.
The mount must be trusted and allow private writes. An absent mount
skips the run without creating a fallback directory. Every Sunday at
05:30 a fresh verified local generation is encrypted on the mounted
volume and read back for a full restore before publication. The last
two successful archives are kept. The local ledger tracks only archives
created by this installation. Keep the same mount, folder and key for
each retention series. Changing destinations may leave older archives.

The example explicitly enables a complete copy. With `COXINHA_BACKUP_AUDIO=1`
the encrypted archive must restore exactly the local snapshot, including
every remaining recording. Compression is lossless. Omit the setting or
use `0` to exclude audio by extension. Existing archives keep their
original policy. Voice profiles, notes and metadata remain sensitive
even without recordings.

Timers catch up after the next user login. Failed jobs retry every 30
minutes up to six starts in six hours. Inspect the journal for a verified
restore, a skip or a failure. Disable timers to pause future runs.

```sh
journalctl --user -u 'coxinha-backup@*.service' -n 20
systemctl --user disable --now coxinha-backup-{daily,weekly}.timer
```

## Recovery drill

Use a **new directory** on private storage, never the live profile.
Use either the local directory or one encrypted file. The parent must
exist. A failed check may leave a partial directory. Do not use it.

```sh
coxinha-backup restore --source ~/.local/share/coxinha-backups/latest --to ~/restore-local
coxinha-backup restore --source "$ARCHIVE" --key "$IDENTITY" --to ~/restore-weekly
```

Only use the result after the command exits successfully. Verify the expected
meeting count and inspect the notes. To recover, keep the old profile,
quit the desktop when idle and point the launcher at the restored copy.
For older snapshots without the note index, use Settings → Storage → Rebuild index.
Check the board and meeting list before resuming scheduled backups.
An archive without audio restores text and metadata but cannot replay
or retranscribe missing tracks.
