#!/usr/bin/env bash
# IDE Make runners may inherit pnpm's launcher without the NVM Node directory.
set -eo pipefail

# Trunk invokes cargo/rustc through PATH. Prefer the user's rustup proxies over
# an older distro Rust that an IDE may put first (e.g. /usr/bin/rustc 1.75).
web_cargo_bin="${CARGO_HOME:-$HOME/.cargo}/bin"
# Add the Cargo bin directory whenever it exists; it may contain Cargo/Rust
# proxies needed by Trunk even when `rustup` itself is not an executable here.
if [[ -d "$web_cargo_bin" ]]; then
    export PATH="$web_cargo_bin:$PATH"
fi

if ! command -v node >/dev/null 2>&1; then
    export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
    if [[ -s "$NVM_DIR/nvm.sh" ]]; then
        # NVM is a shell function, so it must be loaded explicitly outside a login shell.
        source "$NVM_DIR/nvm.sh" --no-use
        if [[ -n "$(nvm_find_nvmrc)" ]]; then
            nvm use --silent >/dev/null
        else
            nvm use --silent default >/dev/null
        fi
    fi
fi

if ! command -v node >/dev/null 2>&1; then
    echo "Node.js is unavailable. Add Node to the IDE's PATH, or install/select an NVM default Node version." >&2
    exit 127
fi

# Trunk parses NO_COLOR as a boolean, unlike tools that use NO_COLOR=1.
if [[ "${NO_COLOR:-}" == "1" ]]; then export NO_COLOR=true; fi
exec "$@"
