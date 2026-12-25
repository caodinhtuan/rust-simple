#!/usr/bin/env bash
# Reproducible local/CI browser suite. It never reads DATABASE_URL or reuses an API.
main() {
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
web_dir="$repo_root/apps/catalog-web"
config_file="${CATALOG_BDD_ENV_FILE:-$web_dir/.env}"
# Parse only BDD/browser settings and the dedicated disposable test DB URL.
# Never source .env or import regular DATABASE_URL_V1/V2 settings.
config_values=$(python3 "$web_dir/scripts/bdd-env.py" "$config_file" "$repo_root/apps/catalog-api/.env")
while IFS='=' read -r name value; do
    [[ -n "$name" ]] || continue
    # Bash 3.2 (the system Bash on macOS) does not support `[[ -v name ]]`.
    # Indirect expansion works on both Bash 3.2 and current Linux Bash.
    if [[ -z "${!name+x}" ]]; then export "$name=$value"; fi
done <<< "$config_values"
export RUST_BACKTRACE="${RUST_BACKTRACE:-1}"
group=""
runner_args=()
while (($#)); do
    case "$1" in
        --group)
            if (($# < 2)) || [[ -n "$group" ]] || [[ -z "$2" ]]; then
                echo "Use --group <tag> once" >&2
                exit 2
            fi
            group="$2"
            shift 2
            ;;
        *)
            runner_args+=("$1")
            shift
            ;;
    esac
done
if [[ -n "$group" && ! "$group" =~ ^[a-z][a-z0-9_-]*$ ]]; then
    echo "Invalid BDD group tag: $group" >&2
    exit 2
fi
log_root=$(python3 - "${CATALOG_BDD_LOG_ROOT:-logs/test-catalog-bdd}" "$repo_root" <<'PY'
import sys
from pathlib import Path
repo = Path(sys.argv[2]).resolve()
root = Path(sys.argv[1]).expanduser()
if not root.is_absolute():
    root = repo / root
root = root.resolve()
if root.is_relative_to(repo) and not root.is_relative_to(repo / 'logs'):
    raise SystemExit('CATALOG_BDD_LOG_ROOT inside the project must be under logs/')
print(root)
PY
)
while :; do
    run_stamp="$(date +'%Y-%m-%d/%H.%M.%S.%3N')"
    run_date="${run_stamp%%/*}"
    run_time="${run_stamp#*/}"
    run_date_dir="$log_root/$run_date"
    mkdir -p "$run_date_dir"
    run_dir="$run_date_dir/$run_time"
    if mkdir "$run_dir" 2>/dev/null; then
        break
    fi
    if [[ ! -d "$run_dir" ]]; then
        echo "Unable to create BDD run directory: $run_dir" >&2
        exit 1
    fi
    sleep 0.01
done
# Keep terminal output visible while capturing both stdout and stderr, including
# failures before Cucumber starts. Individual service logs remain alongside it.
exec > >(tee "$run_dir/run.log") 2>&1
echo "BDD config: $config_file"
api_port_request="${CATALOG_BDD_API_PORT:-}"
web_port_request="${CATALOG_BDD_WEB_PORT:-}"
selected_ports=$(python3 "$web_dir/scripts/bdd-ports.py" select \
    "$api_port_request" "$web_port_request")
read -r api_port web_port <<< "$selected_ports"
driver="${CHROMEDRIVER_BIN:-chromedriver}"
api_url="http://127.0.0.1:$api_port"
web_url="http://127.0.0.1:$web_port"
versions="${CATALOG_BDD_API_VERSIONS:-v1}"
case "$versions" in
    v1) storage_features=sqlite ;;
    v2) storage_features=postgres ;;
    v1,v2) storage_features=sqlite,postgres ;;
    *) echo "CATALOG_BDD_API_VERSIONS must be v1, v2 or v1,v2" >&2; exit 2 ;;
esac
selected_version=v1
if [[ "$versions" == v2 ]]; then selected_version=v2; fi
selected_version="${CATALOG_BDD_API_VERSION:-$selected_version}"
case ",$versions," in
    *",$selected_version,"*) ;;
    *) echo "CATALOG_BDD_API_VERSION must be enabled in CATALOG_BDD_API_VERSIONS" >&2; exit 2 ;;
esac
if [[ "$selected_version" != v1 && "$selected_version" != v2 ]]; then
    echo "CATALOG_BDD_API_VERSION must be v1 or v2" >&2; exit 2
fi
requested_version="${CATALOG_BDD_REQUESTED_API_VERSION:-$selected_version}"
if [[ ! "$requested_version" =~ ^v[1-9][0-9]*$ ]]; then
    echo "CATALOG_BDD_REQUESTED_API_VERSION must be a positive API version (vN)" >&2; exit 2
fi
if [[ "${CATALOG_BDD_METRICS:-0}" == 1 && "$versions" != v1 ]]; then
    echo "Browser metrics currently require API versions=v1 (SQLite fixture setup)" >&2
    exit 2
fi
variant="${CATALOG_BDD_VARIANT:-lab}"
case "$variant" in
    lab) api_features="$storage_features,lab"; target_suffix=""; tags='not @admin'; web_args=() ;;
    admin) api_features="$storage_features"; target_suffix=-admin; tags='not @lab'; web_args=(index-admin.html --no-default-features) ;;
    *) echo "Unknown CATALOG_BDD_VARIANT: $variant (expected lab or admin)" >&2; exit 1 ;;
esac
if [[ "$versions" != "v1,v2" ]]; then tags="($tags) and not @dual"; fi
if [[ -n "$group" ]]; then
    tags="($tags) and @$group"
fi
if [[ "${CATALOG_BDD_RELEASE:-0}" == 1 ]]; then web_args+=(--release); fi
api_target="$repo_root/target/catalog-api-bdd$target_suffix"
web_target="$repo_root/target/catalog-web-bdd$target_suffix"
owned_pids=()
pg_schema=""
cleanup() {
    local result=$?
    trap - EXIT
    # Bash 3.2 with `set -u` errors when expanding an empty array.
    if ((${#owned_pids[@]})); then
        for pid in "${owned_pids[@]}"; do kill "$pid" 2>/dev/null || true; done
        for pid in "${owned_pids[@]}"; do wait "$pid" 2>/dev/null || true; done
    fi
    if [[ -n "$pg_schema" ]]; then
        if ! python3 "$web_dir/scripts/bdd-postgres.py" drop "$pg_schema"; then
            echo "Cleanup failed for owned disposable schema: $pg_schema" >&2
            if [[ "$result" == 0 ]]; then result=1; fi
        fi
    fi
    printf '%s\n' "$result" >"$run_dir/exit-code.txt"
    echo "BDD logs, disposable DB and browser artifacts retained at $run_dir"
    exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
command -v "$driver" >/dev/null || { echo "Set CHROMEDRIVER_BIN to a Chrome-compatible driver" >&2; exit 1; }
echo "BDD endpoints: API=$api_url web=$web_url"

wait_http() {
    local service_pid="${2:-}"
    for attempt in {1..300}; do
        if curl --fail --silent --max-time 1 "$1" >/dev/null; then return; fi
        if [[ -n "$service_pid" ]] && ! kill -0 "$service_pid" 2>/dev/null; then
            break
        fi
        sleep 0.2
    done
    echo "Service unavailable: $1; inspect $run_dir" >&2
    return 1
}
echo "BDD isolated run: $run_dir (API versions: $versions)"
echo "BDD web version: requested=$requested_version expected=$selected_version"
if [[ "$versions" == *v2* ]]; then
    pg_schema=$(python3 "$web_dir/scripts/bdd-postgres.py" create)
    echo "Disposable PostgreSQL schema: $pg_schema" > "$run_dir/postgres-schema.txt"
fi
cd "$repo_root"
cargo build --locked --target-dir "$api_target" -p catalog-api --no-default-features --features "$api_features" --bin catalog-api
BIND_ADDR="127.0.0.1:$api_port" API_ENABLED_VERSIONS="$versions" \
  DATABASE_URL_V1="sqlite://$run_dir/catalog.sqlite" \
  DATABASE_URL_V2="${CATALOG_V2_TEST_DATABASE_URL:-}" DATABASE_SCHEMA_V2="$pg_schema" \
  CORS_ALLOWED_ORIGIN="$web_url" LOG_DIR="$run_dir/api-logs" \
  "$api_target/debug/catalog-api" >"$run_dir/api.log" 2>&1 &
owned_pids+=("$!")
wait_http "$api_url/health"
cd "$web_dir"
if [[ -n "${CATALOG_BDD_PREBUILT_DIST:-}" ]]; then
    [[ "${CATALOG_BDD_RELEASE:-0}" == 1 ]] || { echo "Prebuilt acceptance requires CATALOG_BDD_RELEASE=1" >&2; exit 1; }
    [[ -f "$CATALOG_BDD_PREBUILT_DIST/index.html" ]] || { echo "Prebuilt dist must contain index.html" >&2; exit 1; }
    echo "Testing existing release artifact: $CATALOG_BDD_PREBUILT_DIST"
    mkdir "$run_dir/dist"
    cp -a "$CATALOG_BDD_PREBUILT_DIST/." "$run_dir/dist/"
else
npm run source:build
npm run css:build
# Keep build-only settings scoped to Trunk so the API, web server and Cucumber
# runner do not inherit build routing or target-directory overrides.
build_web() {
    env -u NO_COLOR \
      CATALOG_API_URL="$api_url" CATALOG_API_VERSION="$requested_version" CARGO_TARGET_DIR="$web_target" \
      trunk build "${web_args[@]}" --dist "$run_dir/dist" >"$run_dir/build.log" 2>&1 || {
        cat "$run_dir/build.log"
        return 1
      }
}
# Bash 3.2 treats expansion of an empty array as unset under `set -u`; call the
# build function with or without variant flags instead of expanding an empty array.
if ((${#web_args[@]})); then
    build_web "${web_args[@]}"
else
    build_web
fi
fi
python3 scripts/serve-bdd.py "$run_dir/dist" --port "$web_port" >"$run_dir/web.log" 2>&1 &
owned_pids+=("$!")
driver_port=$(python3 "$web_dir/scripts/bdd-ports.py" driver "$api_port" "$web_port" "${CATALOG_BDD_DRIVER_PORT:-}")
wait_http "$web_url/"
export CATALOG_BDD_API_VERSION="$selected_version"
export CATALOG_BDD_RUN_DIR="$run_dir" CATALOG_BDD_SQLITE_PATH="$run_dir/catalog.sqlite"
export CATALOG_BDD_DISPOSABLE=1 CATALOG_BDD_API_URL="$api_url" CATALOG_WEB_BASE_URL="$web_url"
export WEBDRIVER_URL="http://127.0.0.1:$driver_port"
artifact_dir="${CATALOG_BDD_ARTIFACT_DIR:-$run_dir/artifacts}"
if [[ -n "$group" ]]; then artifact_dir="$artifact_dir/$group"; fi
export CATALOG_BDD_ARTIFACT_DIR="$artifact_dir"
if [[ "${CATALOG_BDD_METRICS:-0}" != 1 ]]; then
    # Release Cargo's build lock before browser scenarios run. Otherwise the
    # entire suite blocks Trunk dev builds and other browser variants.
    cargo test --locked --features gherkin-tests --test catalog_web --no-run --message-format=json >"$run_dir/runner-build.json"
    runner_binary=$(python3 - "$run_dir/runner-build.json" <<'PY'
import json, sys
from pathlib import Path
artifacts = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines() if line.strip()]
binaries = [item['executable'] for item in artifacts
            if item.get('reason') == 'compiler-artifact'
            and item.get('target', {}).get('name') == 'catalog_web'
            and item.get('executable')]
if len(binaries) != 1:
    raise SystemExit(f'Expected one browser runner executable, got {len(binaries)}')
print(binaries[0])
PY
    )
fi

driver_command=("$driver" --port="$driver_port" --verbose --enable-chrome-logs)
echo "ChromeDriver=127.0.0.1:$driver_port"
if [[ "${CATALOG_BDD_XEPHYR:-0}" == 1 && "${CATALOG_BDD_INSIDE_XEPHYR:-0}" != 1 ]]; then
    # Open the desktop window only when the builds and web server are ready.
    bash scripts/test-bdd-xephyr.sh -- bash -c 'log=$1; shift; exec "$@" >"$log" 2>&1' \
        _ "$run_dir/webdriver.log" "${driver_command[@]}" &
else
    "${driver_command[@]}" >"$run_dir/webdriver.log" 2>&1 &
fi
driver_pid=$!
owned_pids+=("$driver_pid")
wait_http "http://127.0.0.1:$driver_port/status" "$driver_pid"

if [[ "${CATALOG_BDD_METRICS:-0}" == 1 ]]; then
    python3 scripts/measure-browser.py
else
    # Keep the no-argument case separate for Bash 3.2 with `set -u`.
    if ((${#runner_args[@]})); then
        "$runner_binary" --tags "$tags" "${runner_args[@]}" 2>&1 | tee "$run_dir/cucumber.log"
    else
        "$runner_binary" --tags "$tags" 2>&1 | tee "$run_dir/cucumber.log"
    fi
    python3 - "$run_dir/cucumber.log" <<'PY'
import re, sys
from pathlib import Path
summary = Path(sys.argv[1]).read_text()
if not re.search(r"[1-9][0-9]* scenarios? \(", summary):
    raise SystemExit("BDD refused an empty scenario selection; check the feature glob/tags")
PY
fi

}
main "$@"
