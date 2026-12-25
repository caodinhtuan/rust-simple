#!/usr/bin/env bash
# Dispatch browser BDD to the current platform, using WSL only as a checked
# fallback when invoked from Windows Git Bash/MSYS.
set -eo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
web_dir="$repo_root/apps/catalog-web"
browser_script="$web_dir/scripts/test-browser.sh"
mode="${1:-}"

# Load only variables whitelisted by bdd-env.py, retaining already-exported
# shell/Make values as the highest-priority configuration source.
load_bdd_settings() {
    local config_file="${CATALOG_BDD_ENV_FILE:-$web_dir/.env}"
    local config_values name value
    config_values=$(python3 "$web_dir/scripts/bdd-env.py" "$config_file" "$repo_root/apps/catalog-api/.env")
    while IFS='=' read -r name value; do
        [[ -n "$name" ]] || continue
        if [[ -z "${!name+x}" ]]; then export "$name=$value"; fi
    done <<< "$config_values"
}

# Report native Windows dependencies that would prevent test-browser.sh from
# building the app or controlling a local Chrome session.
missing_common_tools() {
    local missing=() tool driver chrome
    for tool in cargo node npm python3 curl; do
        command -v "$tool" >/dev/null 2>&1 || missing+=("$tool")
    done
    command -v trunk >/dev/null 2>&1 || missing+=(trunk)
    command -v rustup >/dev/null 2>&1 || missing+=(rustup)
    if command -v rustup >/dev/null 2>&1 &&
       ! rustup target list --installed 2>/dev/null | grep -Fxq 'wasm32-unknown-unknown'; then
        missing+=("Rust target wasm32-unknown-unknown")
    fi
    driver="${CHROMEDRIVER_BIN:-chromedriver}"
    command -v "$driver" >/dev/null 2>&1 || missing+=("ChromeDriver ($driver)")
    chrome="${CHROME_BINARY:-}"
    if [[ -n "$chrome" ]]; then
        command -v "$chrome" >/dev/null 2>&1 || [[ -x "$chrome" || -f "$chrome" ]] || missing+=("Chrome ($chrome)")
    elif ! command -v google-chrome >/dev/null 2>&1 &&
         ! command -v chromium >/dev/null 2>&1 &&
         ! command -v chromium-browser >/dev/null 2>&1 &&
         ! command -v chrome.exe >/dev/null 2>&1 &&
         [[ ! -x "/c/Program Files/Google/Chrome/Application/chrome.exe" ]] &&
         [[ ! -x "/c/Program Files (x86)/Google/Chrome/Application/chrome.exe" ]]; then
        missing+=(Chrome)
    fi
    if [[ "${CATALOG_BDD_API_VERSIONS:-v1}" == *v2* ]] && ! command -v psql >/dev/null 2>&1; then
        missing+=(psql)
    fi
    if [[ "${CATALOG_BDD_API_VERSIONS:-v1}" == *v2* && -z "${CATALOG_V2_TEST_DATABASE_URL:-}" ]]; then
        missing+=(CATALOG_V2_TEST_DATABASE_URL)
    fi
    if ((${#missing[@]})); then printf '%s\n' "${missing[@]}"; fi
}

# Check the Linux-side toolchain separately; Windows executable paths from the
# shared .env must never be treated as WSL browser binaries.
missing_wsl_tools() {
    local missing=() tool driver
    for tool in cargo node npm python3 curl trunk; do
        command -v "$tool" >/dev/null 2>&1 || missing+=("$tool")
    done
    command -v rustup >/dev/null 2>&1 || missing+=(rustup)
    if command -v rustup >/dev/null 2>&1 &&
       ! rustup target list --installed 2>/dev/null | grep -Fxq 'wasm32-unknown-unknown'; then
        missing+=("Rust target wasm32-unknown-unknown")
    fi
    if [[ "${CATALOG_BDD_API_VERSIONS:-v1}" == *v2* ]]; then
        command -v psql >/dev/null 2>&1 || missing+=(psql)
        [[ -n "${CATALOG_V2_TEST_DATABASE_URL:-}" ]] || missing+=(CATALOG_V2_TEST_DATABASE_URL)
    fi
    driver="${CATALOG_BDD_WSL_CHROMEDRIVER_BIN:-chromedriver}"
    command -v "$driver" >/dev/null 2>&1 || missing+=("ChromeDriver ($driver)")
    chrome="${CATALOG_BDD_WSL_CHROME_BINARY:-}"
    if [[ -n "$chrome" ]]; then
        command -v "$chrome" >/dev/null 2>&1 || [[ -x "$chrome" || -f "$chrome" ]] || missing+=("Chrome ($chrome)")
    elif ! command -v google-chrome >/dev/null 2>&1 &&
         ! command -v chromium >/dev/null 2>&1 &&
         ! command -v chromium-browser >/dev/null 2>&1; then
        missing+=(Chrome)
    fi
    if [[ "${CATALOG_BDD_HEADED:-0}" == 1 && -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
        missing+=("headed display (WSLg or X11)")
    fi
    if ((${#missing[@]})); then printf '%s\n' "${missing[@]}"; fi
}

if [[ "$mode" == --wsl-probe ]]; then
    shift
    # Python 3.9+ is required by bdd-env.py (Path.is_relative_to).
    if ! python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' >/dev/null 2>&1; then
        echo "WSL requires Python 3.9 or newer for BDD configuration parsing." >&2
        exit 1
    fi
    load_bdd_settings
    # Force WSL-native browser tools after loading shared config, which may
    # contain CHROME_BINARY/CHROMEDRIVER_BIN paths from the Windows host.
    export CHROMEDRIVER_BIN="${CATALOG_BDD_WSL_CHROMEDRIVER_BIN:-chromedriver}"
    if [[ -n "${CATALOG_BDD_WSL_CHROME_BINARY:-}" ]]; then
        export CHROME_BINARY="$CATALOG_BDD_WSL_CHROME_BINARY"
    elif command -v google-chrome >/dev/null 2>&1; then
        export CHROME_BINARY=google-chrome
    elif command -v chromium >/dev/null 2>&1; then
        export CHROME_BINARY=chromium
    elif command -v chromium-browser >/dev/null 2>&1; then
        export CHROME_BINARY=chromium-browser
    fi
    missing=()
    while IFS= read -r item; do [[ -n "$item" ]] && missing+=("$item"); done < <(missing_wsl_tools)
    if ((${#missing[@]})); then
        printf 'WSL is missing: %s\n' "${missing[*]}" >&2
        exit 1
    fi
    exit 0
fi

if [[ "$mode" == --wsl-run ]]; then
    shift
    # This mode is entered only after the Windows-side WSL probe succeeds; keep
    # the original FEATURE/GROUP arguments and execute the Linux browser runner.
    load_bdd_settings
    # Ignore host-native browser paths in the shared .env and choose Linux
    # executables or explicit CATALOG_BDD_WSL_* overrides instead.
    export CHROMEDRIVER_BIN="${CATALOG_BDD_WSL_CHROMEDRIVER_BIN:-chromedriver}"
    if [[ -n "${CATALOG_BDD_WSL_CHROME_BINARY:-}" ]]; then
        export CHROME_BINARY="$CATALOG_BDD_WSL_CHROME_BINARY"
    elif command -v google-chrome >/dev/null 2>&1; then
        export CHROME_BINARY=google-chrome
    elif command -v chromium >/dev/null 2>&1; then
        export CHROME_BINARY=chromium
    else
        export CHROME_BINARY=chromium-browser
    fi
    exec bash "$web_dir/scripts/with-node.sh" bash "$browser_script" "$@"
fi

case "$(uname -s 2>/dev/null || true)" in
    MINGW*|MSYS*|CYGWIN*)
        # Python on Windows commonly exposes `python` instead of `python3`.
        # This shim lets the existing scripts use their standard command name.
        export PATH="$web_dir/scripts/windows-bin:$PATH"
        native_missing=()
        # Check the supported Python version before running the parser; if it is
        # missing/old, skip native parsing so the WSL fallback can still proceed.
        if command -v python >/dev/null 2>&1 &&
           python -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' >/dev/null 2>&1; then
            load_bdd_settings
        else
            native_missing+=("Python-3.9+")
        fi
        while IFS= read -r item; do [[ -n "$item" ]] && native_missing+=("$item"); done < <(missing_common_tools)
        if ((${#native_missing[@]} == 0)); then
            exec bash "$web_dir/scripts/with-node.sh" bash "$browser_script" "$@"
        fi

        echo "Native Windows BDD prerequisites missing: ${native_missing[*]}" >&2
        if ! command -v wsl.exe >/dev/null 2>&1; then
            echo "WSL is not available. Install the listed native tools, or install WSL2 with Ubuntu and its BDD tools." >&2
            exit 1
        fi
        if ! wsl.exe --exec bash -lc 'command -v bash >/dev/null 2>&1' >/dev/null 2>&1; then
            echo "WSL is installed but has no usable default Linux distribution. Install/configure Ubuntu, then install its BDD tools." >&2
            exit 1
        fi

        # WSL sees the same checkout through /mnt/<drive>. Convert through
        # cygpath/wslpath so spaces and non-C drive letters remain intact.
        command -v cygpath >/dev/null 2>&1 || { echo "Git Bash cygpath is required to map this checkout into WSL." >&2; exit 1; }
        windows_root="$(cygpath -w "$repo_root")" || { echo "Could not convert the checkout path for WSL." >&2; exit 1; }
        wsl_root="$(MSYS_NO_PATHCONV=1 wsl.exe --exec wslpath -a "$windows_root" 2>/dev/null | tr -d '\r')" || {
            echo "Could not map the Windows checkout into WSL." >&2; exit 1;
        }
        [[ -n "$wsl_root" ]] || { echo "WSL returned an empty checkout path." >&2; exit 1; }

        # WSLENV forwards only BDD settings and the dedicated disposable test
        # database URL; /p translates the two path-valued settings for Linux.
        export CATALOG_BDD_WSL_CHROMEDRIVER_BIN="${CATALOG_BDD_WSL_CHROMEDRIVER_BIN:-chromedriver}"
        # WSLENV is an explicit allowlist: do not pass unrelated Windows
        # secrets or regular API DATABASE_URL values into the Linux process.
        export WSLENV="${WSLENV:+$WSLENV:}CATALOG_BDD_HEADED:CATALOG_BDD_STEP_DELAY_MS:CATALOG_BDD_API_VERSIONS:CATALOG_BDD_VARIANT:CATALOG_BDD_API_VERSION:CATALOG_BDD_RELEASE:CATALOG_BDD_METRICS:CATALOG_BDD_API_PORT:CATALOG_BDD_WEB_PORT:CATALOG_BDD_DRIVER_PORT:CATALOG_BDD_ENV_FILE/p:CATALOG_BDD_LOG_ROOT/p:CATALOG_BDD_WSL_CHROMEDRIVER_BIN:CATALOG_BDD_WSL_CHROME_BINARY:CATALOG_V2_TEST_DATABASE_URL:RUST_BACKTRACE"
        if ! MSYS_NO_PATHCONV=1 wsl.exe --cd "$wsl_root" --exec bash apps/catalog-web/scripts/test-bdd-platform.sh --wsl-probe; then
            echo "WSL is present, but its BDD prerequisites are incomplete. Install Rust/Cargo with wasm32-unknown-unknown, Node.js/npm, Trunk, Python 3.9+, curl, Chrome/ChromeDriver, and PostgreSQL client tools plus CATALOG_V2_TEST_DATABASE_URL when running API v2." >&2
            exit 1
        fi

        echo "Native Windows prerequisites are incomplete; running BDD in the ready WSL environment."
        # Disable MSYS argument rewriting so /mnt/... reaches wsl.exe unchanged.
        MSYS_NO_PATHCONV=1 wsl.exe --cd "$wsl_root" --exec bash apps/catalog-web/scripts/test-bdd-platform.sh --wsl-run "$@"
        exit $?
        ;;
    *)
        exec bash "$web_dir/scripts/with-node.sh" bash "$browser_script" "$@"
        ;;
esac
