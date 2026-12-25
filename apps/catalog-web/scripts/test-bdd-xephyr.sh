#!/usr/bin/env bash
# Run a headed BDD command in a nested X server so Chrome cannot activate
# windows on the user's desktop while the suite runs.
set -euo pipefail

if [[ "${1:-}" != "--" ]] || (($# < 2)); then
    echo "Usage: $0 -- <command> [args...]" >&2
    exit 2
fi
shift

for tool in Xephyr xauth mcookie xdotool xdpyinfo timeout; do
    command -v "$tool" >/dev/null || {
        echo "Missing $tool; install the Xephyr/X11 utilities to run isolated headed BDD." >&2
        exit 1
    }
done
if [[ -z "${DISPLAY:-}" ]]; then
    echo "No desktop DISPLAY is set; run this target from the Linux desktop session." >&2
    exit 1
fi
if [[ "${XDG_SESSION_TYPE:-x11}" == "wayland" ]]; then
    echo "Focus restoration is currently supported on X11 sessions, not native Wayland." >&2
    exit 1
fi

screen="${CATALOG_BDD_XEPHYR_SCREEN:-1440x1000}"
requested_display="${CATALOG_BDD_XEPHYR_DISPLAY:-}"
if [[ -n "$requested_display" && ! "$requested_display" =~ ^:[0-9]+$ ]]; then
    echo "CATALOG_BDD_XEPHYR_DISPLAY must look like :90." >&2
    exit 2
fi
display=""
if [[ -n "$requested_display" ]]; then
    display_number="${requested_display#:}"
    socket="/tmp/.X11-unix/X$display_number"
    lock="/tmp/.X$display_number-lock"
    if [[ -e "$socket" || -e "$lock" ]]; then
        echo "Nested display $requested_display is already in use (socket or lock exists)." >&2
        exit 1
    fi
    display="$requested_display"
else
    # Skip both live sockets and stale X server lock files.
    for display_number in $(seq 90 109); do
        socket="/tmp/.X11-unix/X$display_number"
        lock="/tmp/.X$display_number-lock"
        if [[ ! -e "$socket" && ! -e "$lock" ]]; then
            display=":$display_number"
            break
        fi
    done
    if [[ -z "$display" ]]; then
        echo "No free Xephyr display found in :90-:109; set CATALOG_BDD_XEPHYR_DISPLAY." >&2
        exit 1
    fi
fi

original_focus="$(xdotool getwindowfocus 2>/dev/null || true)"
runtime_dir="$(mktemp -d "${TMPDIR:-/tmp}/catalog-bdd-xephyr.XXXXXX")"
chmod 700 "$runtime_dir"
auth_file="$runtime_dir/Xauthority"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
log_root="$repo_root/logs/web/xephyr"
mkdir -p "$log_root"
server_log="$(mktemp "$log_root/xephyr.XXXXXXXX.log")"
touch "$auth_file"
xauth -f "$auth_file" add "$display" MIT-MAGIC-COOKIE-1 "$(mcookie)"

server_pid=""
command_pid=""
cleanup() {
    local result=$?
    trap - EXIT INT TERM
    if [[ -n "$command_pid" ]]; then
        kill "$command_pid" 2>/dev/null || true
        wait "$command_pid" 2>/dev/null || true
    fi
    if [[ -n "$server_pid" ]]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    if [[ "$result" != 0 && "$result" != 130 && "$result" != 143 && -s "$server_log" ]]; then
        echo "Xephyr log:" >&2
        cat "$server_log" >&2
    fi
    rm -rf "$runtime_dir"
    exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

Xephyr "$display" -auth "$auth_file" -screen "$screen" -noreset >"$server_log" 2>&1 &
server_pid=$!

ready=0
for _ in $(seq 1 100); do
    if ! kill -0 "$server_pid" 2>/dev/null; then
        echo "Xephyr stopped before the nested display became ready." >&2
        exit 1
    fi
    if XAUTHORITY="$auth_file" xdpyinfo -display "$display" >/dev/null 2>&1; then
        ready=1
        break
    fi
    sleep 0.1
done
if [[ "$ready" != 1 ]]; then
    echo "Timed out waiting for Xephyr display $display." >&2
    exit 1
fi

# Wait for the outer window manager to map Xephyr, then return keyboard focus
# to the window active before this target started. windowfocus does not raise
# that window, so Xephyr stays visible for observation.
timeout 10 xdotool search --sync --onlyvisible --class Xephyr >/dev/null || {
    echo "Xephyr opened its display but its desktop window was not mapped." >&2
    exit 1
}
if [[ -n "$original_focus" ]]; then
    xdotool windowfocus --sync "$original_focus" || true
fi

echo "Running headed BDD in Xephyr display $display ($screen); desktop focus restored."
DISPLAY="$display" XAUTHORITY="$auth_file" CATALOG_BDD_XEPHYR=1 CATALOG_BDD_INSIDE_XEPHYR=1 "$@" <&0 &
command_pid=$!
wait "$command_pid"
