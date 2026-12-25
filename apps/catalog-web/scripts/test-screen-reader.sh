#!/usr/bin/env bash
# Orca speech-generation smoke test on an isolated X11/accessibility bus.
# Uses Speech Dispatcher's dummy output: no audible or human-listening acceptance.
set -euo pipefail
web_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
repo_root="$(cd "$web_dir/../.." && pwd)"
for dependency in orca Xvfb dbus-run-session dbus-update-activation-environment speech-dispatcher gsettings python3; do
    command -v "$dependency" >/dev/null || { echo "Missing dependency: $dependency" >&2; exit 1; }
done
log_root="$repo_root/logs/web/screen-reader"
mkdir -p "$log_root"
sr_dir="$(mktemp -d "$log_root/run.XXXXXXXX")"
export CATALOG_SR_DIR="$sr_dir" CATALOG_SR_REPO="$repo_root"
export XDG_CONFIG_HOME="$sr_dir/config" XDG_CACHE_HOME="$sr_dir/cache"
export XDG_DATA_HOME="$sr_dir/data" XDG_RUNTIME_DIR="$sr_dir/runtime"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR" "$sr_dir/orca" "$sr_dir/speechd/modules"
chmod 700 "$XDG_RUNTIME_DIR"
: > "$sr_dir/speechd/modules/dummy.conf"
cat > "$sr_dir/speechd/speechd.conf" <<EOF
AddModule "dummy" "sd_dummy" "dummy.conf"
DefaultModule dummy
LogLevel 3
EOF
cat > "$sr_dir/session.sh" <<'INNER'
set -euo pipefail
cd "$CATALOG_SR_REPO"
sr_dir="$CATALOG_SR_DIR"
unset AT_SPI_BUS_ADDRESS SESSION_MANAGER
owned_pids=()
cleanup() {
    for pid in "${owned_pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    for pid in "${owned_pids[@]}"; do wait "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
Xvfb -displayfd 3 -screen 0 1440x1000x24 -nolisten tcp 3>"$sr_dir/display" >"$sr_dir/xvfb.log" 2>&1 &
owned_pids+=("$!")
for attempt in {1..50}; do [[ -s "$sr_dir/display" ]] && break; sleep .1; done
[[ -s "$sr_dir/display" ]] || { echo 'Xvfb did not start' >&2; exit 1; }
export DISPLAY=":$(cat "$sr_dir/display")" NO_AT_BRIDGE=0
# Without this update, D-Bus activation may use the caller's DISPLAY and attach
# the accessibility registry to that desktop instead of this private X server.
dbus-update-activation-environment DISPLAY XDG_RUNTIME_DIR XDG_CONFIG_HOME XDG_CACHE_HOME XDG_DATA_HOME
speech-dispatcher -s -C "$sr_dir/speechd" -S "$sr_dir/speech.sock" -P "$sr_dir/speech.pid" -L "$sr_dir" >"$sr_dir/speechd.out" 2>&1 &
owned_pids+=("$!")
export SPEECHD_ADDRESS="unix_socket:$sr_dir/speech.sock"
gsettings set org.gnome.desktop.interface toolkit-accessibility true
orca --user-prefs "$sr_dir/orca" --debug-file "$sr_dir/orca.log" --enable speech --disable braille >"$sr_dir/orca.out" 2>&1 &
owned_pids+=("$!")
sleep 2
kill -0 "${owned_pids[2]}" || { cat "$sr_dir/orca.out" >&2; exit 1; }
export CATALOG_BDD_HEADED=1 CATALOG_BDD_VARIANT=admin CATALOG_BDD_RELEASE=1
export CATALOG_BDD_API_PORT="${CATALOG_BDD_API_PORT:-3343}"
export CATALOG_BDD_WEB_PORT="${CATALOG_BDD_WEB_PORT:-8143}"
export CATALOG_BDD_DRIVER_PORT="${CATALOG_BDD_DRIVER_PORT:-4483}"
bash apps/catalog-web/scripts/test-browser.sh --input tests/features/accessibility.feature >"$sr_dir/bdd.log" 2>&1
INNER
trap 'echo "Orca transcript, BDD log and report retained at $sr_dir"' EXIT
dbus-run-session -- bash "$sr_dir/session.sh" >"$sr_dir/session.log" 2>&1 || {
    tail -30 "$sr_dir/bdd.log" "$sr_dir/orca.out" "$sr_dir/session.log" 2>/dev/null >&2
    exit 1
}
python3 - "$sr_dir" <<'PY'
import json, re, sys
from pathlib import Path
root = Path(sys.argv[1])
lines = [line for line in (root / 'orca.log').read_text().splitlines() if 'SPEECH OUTPUT:' in line]
markers = ['Delete this record', 'Cancel', 'Product tags', 'Close', 'Category editable combo box',
           'Load more', 'Retry', 'Loading options', 'No matching records']
counts = {marker: sum(marker in line for line in lines) for marker in markers}
# A generated fixture name must come from this BDD run, not another desktop.
run = re.search(r'BDD isolated run: (.+)', (root / 'bdd.log').read_text())
assert run, 'Missing disposable BDD run'
artifacts = Path(run[1]) / 'artifacts'
tokens = [p.stem for p in artifacts.glob('*.html')]
assert tokens and all(any(token in line for line in lines) for token in tokens), 'Missing per-scenario speech evidence'
report = {'kind': 'Orca speech-generation smoke, dummy audio output', 'markers': counts,
          'scenarios_with_speech': len(tokens), 'bdd_directory': run[1],
          'human_listening_verified': False, 'real_mobile_screen_reader_verified': False}
(root / 'screen-reader-report.json').write_text(json.dumps(report, indent=2) + '\n')
assert all(counts.values()), f'Missing speech output: {counts}'
print(json.dumps(report, indent=2))
PY
