# BDD cross-platform support plan

**Status:** dispatcher implemented; Windows execution evidence pending  
**Scope:** browser BDD for `apps/catalog-web`, including headless and headed workflows.

## Current behavior

- `make test-bdd` and `make test-bdd-headed` go through `test-bdd-platform.sh`.
- `test-browser.sh` starts Cargo, npm, Trunk, Python, curl, ChromeDriver and Chrome; the Windows dispatcher preflights
  runtime dependencies before dispatch.
- Linux headed mode uses `test-bdd-xephyr.sh` with Xephyr/X11. macOS and native Windows headed mode open Chrome
  directly.
- Windows native prerequisite checks and WSL fallback are implemented. WSL fallback uses the current checkout and
  forwards only BDD settings plus the dedicated disposable database URL.
- Env loading in `test-browser.sh` now uses syntax compatible with macOS Bash 3.2 and common Linux Bash versions.
  Cleanup also needs to remain compatible with Bash 3.2 under `set -u`.

## Proposed support matrix

1. **Linux:** headless and headed through Xephyr/X11.
2. **macOS:** headless and headed using Bash, Make, Chrome and ChromeDriver; headed mode opens Chrome directly.
3. **Windows:** prefer native execution when its preflight finds a complete supported toolchain. If native requirements
   are missing, detect an already-installed WSL distribution and check its Linux toolchain; when usable, rerun the same
   requested BDD target inside WSL. Do not install WSL or a distribution automatically. If neither path is ready, print
   which dependencies are missing and give setup instructions.

## Windows dispatch behavior

The launcher should keep one command interface (`make test-bdd` / `make test-bdd-headed`) and cover these cases in
order:

1. **Native prerequisites pass:** run in the current Windows environment and open native Chrome for headed mode.
2. **Native prerequisites fail, WSL is installed and its prerequisites pass:** forward the target, `FEATURE`, `GROUP`,
   `DELAY`, and relevant `CATALOG_BDD_*` settings to WSL; convert the repository path and execute from the same
   checkout. Headless is expected to work; headed mode requires WSLg/display support and must be preflighted.
3. **WSL exists but its prerequisites fail:** report native and WSL missing dependencies and list the required tools
   and configuration in the Web README.
4. **WSL is absent/unavailable:** do not silently install it or switch to a different checkout; report native
   requirements and an optional WSL setup path.
5. **Already inside WSL/Linux/macOS:** use the platform's normal runner without redispatch, preventing recursion.

Dispatch must preserve exit status and user-visible logs, avoid forwarding unrelated secrets (especially regular API
`DATABASE_URL_*` values), and never select a non-disposable PostgreSQL database. Windows path conversion, paths with
spaces, environment variable quoting, WSL distro selection, and WSLg availability need explicit handling.

## Work after review

- [x] Implement native Windows preflight and dispatch when native tools are ready.
- [x] Implement WSL default-distro detection and preflight; retain the checkout and requested BDD args.
- [x] Make the Xephyr wrapper Linux-only; on macOS and native Windows `test-bdd-headed` opens the local Chrome window.
- [x] Preflight headed display support in WSL (WSLg or X11) and report when unavailable.
- [x] Document supported platforms, required toolchain, Windows dispatch and WSL configuration in the Web README.
- [ ] Check Bash behavior on macOS Bash 3.2, Linux Bash 4+/5, Git Bash/MSYS2, env precedence and paths containing
  spaces. macOS execution passed; Linux pass was reported by Tuấn; Git Bash/MSYS2 and space-containing paths remain
  unverified.
- [ ] Exercise all dispatch branches on Windows: native ready, native missing + WSL ready, WSL installed but missing
  tools, WSL absent, and no recursion from WSL.
- [ ] Run a headless smoke BDD on each supported runtime and a headed smoke where display support is available; record
  versions and evidence.
- [ ] Mark complete only after execution evidence is recorded.

## Decisions from review

- Windows should support native execution when prerequisites pass.
- When native execution is unavailable, detect and use an already-ready WSL environment automatically.
- Keep one BDD command surface and report actionable diagnostics if neither runtime is ready.

## Verification evidence

- macOS: `make test-bdd-headed` passed on 2026-12-05 (15 features, 67 scenarios, 288 steps); logs were retained under
  `logs/test-catalog-bdd/2026-12-05/12.33.00.3N/`.
- Linux: Tuấn reported that the full BDD suite passed; no Linux run log is available in this checkout.
- Windows native and WSL dispatch branches have not been executed yet. Keep the plan open until those branches and
  platform smoke runs have evidence.
