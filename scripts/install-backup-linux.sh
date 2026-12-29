#!/usr/bin/env bash
# Install the per-user command and timers. Scheduling is a separate opt-in.
set -euo pipefail
umask 077
cd "$(dirname "$0")"
lib="$HOME/.local/lib/coxinha/backup"
bin="$HOME/.local/bin"
units="$HOME/.config/systemd/user"
mkdir -p "$lib" "$bin" "$units"
install -m 700 coxinha_backup.py backup_archive.py "$lib/"
if [[ -e "$bin/coxinha-backup" && ! "$bin/coxinha-backup" -ef "$lib/coxinha_backup.py" ]]; then
    echo 'Unexpected command already installed' >&2
    exit 1
fi
ln -sfn "$lib/coxinha_backup.py" "$bin/coxinha-backup"
install -m 600 systemd/coxinha-backup* "$units/"
systemctl --user daemon-reload
