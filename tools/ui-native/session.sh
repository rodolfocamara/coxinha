#!/usr/bin/env bash
# Runs the real app inside a headless nested KWin with its own session bus, so
# nothing reaches the owner's screen, tray, hotkeys or credential store.
#
#   tools/ui-native/session.sh start [--size 1280x800] [--profile DIR] [--bin PATH]
#   tools/ui-native/session.sh stop
#
# The WebKit inspector listens on 127.0.0.1:${COXINHA_UI_NATIVE_PORT:-9333};
# drive it with tools/ui-native/wk.mjs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
unit=coxinha-ui-native
cmd=${1:-start}; shift || true
size=1280x800
profile=
bin="$repo/target/debug/coxinha"
while [ $# -gt 0 ]; do
  case $1 in
    --size) size=$2; shift 2 ;;
    --profile) profile=$2; shift 2 ;;
    --bin) bin=$2; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

if [ "$cmd" = stop ]; then
  systemctl --user stop "$unit" 2>/dev/null || true
  exit 0
fi
[ "$cmd" = start ] || { echo "usage: $0 start|stop" >&2; exit 2; }
[ -x "$bin" ] || { echo "build first: cargo build -p coxinha --bin coxinha --features 'tauri/custom-protocol native-smoke-tests'" >&2; exit 1; }

# A fresh profile unless one is given; the name and marker are what the app's
# native test profile accepts (src-tauri/src/app_paths.rs).
if [ -z "$profile" ]; then
  profile=$(mktemp -d "${TMPDIR:-/tmp}/coxinha-native-test-XXXXXX")
fi
profile=$(realpath "$profile")
mkdir -p "$profile"/{vault,app-data,logs,webview,config,cache,home,tmp}
[ -f "$profile/.coxinha-native-test" ] || uuidgen | tr -d '\n' > "$profile/.coxinha-native-test"
token=$(cat "$profile/.coxinha-native-test")

systemctl --user stop "$unit" 2>/dev/null || true
width=${size%x*}; height=${size#*x}
inner=$(mktemp "${TMPDIR:-/tmp}/coxinha-ui-native-XXXXXX.sh")
cat > "$inner" <<INNER
#!/usr/bin/env bash
echo "\$DBUS_SESSION_BUS_ADDRESS" > "$profile/logs/bus"
export COXINHA_NATIVE_TEST_ROOT="$profile" COXINHA_NATIVE_TEST_TOKEN="$token"
export WEBKIT_INSPECTOR_HTTP_SERVER=127.0.0.1:${COXINHA_UI_NATIVE_PORT:-9333}
unset DISPLAY
exec kwin_wayland --virtual --width $width --height $height --no-lockscreen \
  --socket wayland-coxinha-ui-native --xwayland --exit-with-session "$bin"
INNER
chmod +x "$inner"
# Its own unit: a child of the caller's scope would die with it.
systemd-run --user --unit="$unit" --collect --quiet \
  --property=StandardOutput="file:$profile/logs/session.log" \
  --property=StandardError="file:$profile/logs/session.log" \
  --setenv=XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" \
  --setenv=LANG="${LANG:-C.UTF-8}" \
  dbus-run-session -- "$inner"
for _ in $(seq 60); do
  curl -sf "127.0.0.1:${COXINHA_UI_NATIVE_PORT:-9333}/" | grep -q 'socket/' && break
  read -rt 0.5 < /dev/zero 2>/dev/null || true
done
echo "$profile"
