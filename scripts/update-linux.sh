#!/usr/bin/env bash
# Binary-only update for a compatible, running systemd user service. No downloads.
# Usage: scripts/update-linux.sh /path/to/verified-build [unit.service]
set -euo pipefail
umask 077
candidate=${1:?Pass the verified replacement executable}
unit=${2:-coxinha-app.service}
property() { systemctl --user show "$unit" --property="$1" --value; }
pid=$(property MainPID)
[[ "$pid" -gt 0 && -x "$candidate" ]]
current=$(readlink -e "/proc/$pid/exe")
[[ -f "$current" && ! "$candidate" -ef "$current" ]]

# Resolve the same relative libraries as the installed binary. Stage everything
# before asking the UI to leave so copying never consumes the reconnect window.
next=$(mktemp "$current.next-XXXXXXXX")
trap 'rm -f -- "$next"' EXIT
install -m755 "$candidate" "$next"
if [[ $("$current" cli recorder-protocol) != 1 || $("$next" cli recorder-protocol) != 1 ]]; then
    echo 'Incompatible desktop. Wait for idle capture and use the normal installer.' >&2
    exit 1
fi
request="${XDG_RUNTIME_DIR:?}/coxinha-update-$pid"
mkdir "$request"
trap 'rm -f -- "$next"; rmdir "$request/ready" "$request" 2>/dev/null || true' EXIT
previous="$current.previous-${next##*-}"
ln "$current" "$previous"
[[ "$(property MainPID)" == "$pid" && "/proc/$pid/exe" -ef "$previous" ]]
# Address the running single-instance endpoint. Never launch a second UI.
bus=br.dev.coxinha.app.SingleInstance
owns_bus() {
    local owner
    owner=$(busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus GetConnectionUnixProcessID s "$bus") || return 1
    [[ "$owner" == "u $1" ]]
}
owns_bus "$pid"
busctl --user call -- "$bus" /br/dev/coxinha/app/SingleInstance \
    org.SingleInstance.DBus ExecuteCallback ass 2 "$current" --prepare-update-v1 "$PWD"
# Saving may need a user decision. Never signal or force the running app to exit.
while [[ "$(property MainPID)" == "$pid" ]]; do
    [[ -d "$request" ]] || exit 1
    sleep 0.25
done
[[ -d "$request/ready" && "$(property MainPID)" == 0 && "$(property ExecMainStatus)" == 0 ]]
if [[ "$current" -ef "$previous" ]] && mv -Tf "$next" "$current"; then
    if systemctl --user start "$unit"; then
        sleep 3
        restarted=$(property MainPID)
        if [[ "/proc/$restarted/exe" -ef "$current" ]] && owns_bus "$restarted"; then
            echo "Desktop restarted. Previous executable: $previous"
            exit 0
        fi
    fi
    # Never replace a running process or go back to a pre-protocol writer.
    [[ "$(property MainPID)" == 0 ]] && mv -Tf "$previous" "$current"
fi
systemctl --user start "$unit"
exit 1
