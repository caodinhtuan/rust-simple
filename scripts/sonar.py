# !/usr/bin/env python3
"""Local SonarQube scan and pre-push checks (Python standard library only)."""

import fcntl
import getpass
import hashlib
import json
import os
import secrets
import shlex
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
COVERAGE_TARGET_DIR = ROOT / 'target' / 'sonar-coverage'

LOCK_TIMEOUT = 300
COMMAND_TIMEOUT = 1800
SERVER_TIMEOUT = 15

SONAR_ENV_KEYS = {
    'SONAR_HOST_URL',
    'SONAR_TOKEN',
    'SONAR_COVERAGE_DATABASE_URL',
}

CLIPPY_COMMON = [
    'cargo',
    'clippy',
    '--locked',
    '--workspace',
    '--all-targets',
    '--no-default-features',
]

CLIPPY_TARGETS = [
    ('sqlite', CLIPPY_COMMON + ['--features', 'catalog-api/sqlite']),
    ('postgres', CLIPPY_COMMON + ['--features', 'catalog-api/postgres']),
    (
        'web',
        [
            'cargo',
            'clippy',
            '--locked',
            '--manifest-path',
            'apps/catalog-web/Cargo.toml',
            '--target',
            'wasm32-unknown-unknown',
        ],
    ),
]


def environment(require_sonar=True):
    """Load SonarQube configuration from environment and root .env."""
    env = os.environ.copy()
    env_file = ROOT / '.env'

    if env_file.is_file():
        for number, line in enumerate(
                env_file.read_text(encoding='utf-8').splitlines(),
                1,
        ):
            line = line.strip().removeprefix('export ')

            if not line or line.startswith('#'):
                continue

            key, separator, value = line.partition('=')
            key = key.strip()

            if not separator or key not in SONAR_ENV_KEYS:
                continue

            try:
                parts = shlex.split(value, comments=True)
            except ValueError:
                raise SystemExit(
                    f'Invalid quoting in .env:{number}'
                ) from None

            if len(parts) > 1:
                raise SystemExit(
                    f'Quote values containing spaces in .env:{number}'
                )

            env.setdefault(key, parts[0] if parts else '')

    if require_sonar and not env.get('SONAR_HOST_URL'):
        raise SystemExit(
            'Set SONAR_HOST_URL in root .env or your environment.'
        )

    if require_sonar and env.get('SONAR_TOKEN', '') in {
        '', 'your_sonar_token',
    }:
        raise SystemExit(
            'Set a real SONAR_TOKEN in root .env before scanning/pushing.'
        )

    return env


def command_timeout(args):
    """Return a suitable timeout for each command."""
    if args[0] == 'sonar-scanner':
        return COMMAND_TIMEOUT

    return COMMAND_TIMEOUT


def run(args, env, stdout=None, timeout=None, cwd=ROOT):
    """Execute a command from the project root or a supplied working directory."""
    print('+ ' + shlex.join(args), flush=True)

    try:
        subprocess.run(
            args,
            cwd=cwd,
            env=env,
            stdout=stdout,
            check=True,
            timeout=timeout or command_timeout(args),
        )
    except subprocess.TimeoutExpired:
        raise SystemExit(
            f'Command timed out after {timeout or command_timeout(args)}s: '
            f'{shlex.join(args)}'
        ) from None


@contextmanager
def analysis_lock():
    """Prevent concurrent local SonarQube analyses for this project."""
    lock_id = hashlib.sha256(
        str(ROOT).encode()
    ).hexdigest()[:12]

    lock_directory = Path(tempfile.gettempdir()) / (
        f'rust-simple-sonar-{os.getuid()}-{lock_id}'
    )
    try:
        lock_directory.mkdir(mode=0o700)
    except FileExistsError:
        pass
    directory_info = lock_directory.lstat()
    if (
            not stat.S_ISDIR(directory_info.st_mode)
            or directory_info.st_uid != os.getuid()
            or stat.S_IMODE(directory_info.st_mode) & 0o077
    ):
        raise SystemExit('Unsafe SonarQube lock directory; refusing to continue.')

    lock_path = lock_directory / 'analysis.lock'
    no_follow = getattr(os, 'O_NOFOLLOW', None)
    if no_follow is None:
        raise SystemExit('Safe SonarQube lock files are unsupported on this platform.')
    flags = os.O_CREAT | os.O_RDWR | no_follow | getattr(os, 'O_CLOEXEC', 0)
    lock_descriptor = os.open(lock_path, flags, 0o600)
    lock_info = os.fstat(lock_descriptor)
    if not stat.S_ISREG(lock_info.st_mode) or lock_info.st_uid != os.getuid():
        os.close(lock_descriptor)
        raise SystemExit('Unsafe SonarQube lock file; refusing to continue.')
    os.fchmod(lock_descriptor, 0o600)

    with os.fdopen(lock_descriptor, 'r+') as lock_file:
        deadline = time.monotonic() + LOCK_TIMEOUT
        waiting = False

        while True:
            try:
                fcntl.flock(
                    lock_file.fileno(),
                    fcntl.LOCK_EX | fcntl.LOCK_NB,
                )
                break
            except BlockingIOError:
                if not waiting:
                    print(
                        'Another local SonarQube analysis is running. '
                        f'Waiting up to {LOCK_TIMEOUT}s...',
                        flush=True,
                    )
                    waiting = True

                if time.monotonic() >= deadline:
                    raise SystemExit(
                        'Could not acquire SonarQube analysis lock. '
                        'Another local analysis may still be running.'
                    )

                time.sleep(1)

        print('SonarQube analysis lock acquired.', flush=True)

        try:
            yield
        finally:
            fcntl.flock(lock_file.fileno(), fcntl.LOCK_UN)
            print('SonarQube analysis lock released.', flush=True)


class SonarUnavailable(Exception):
    """SonarQube could not be reached; pre-push may skip the scan."""


def check_server(env):
    """Verify that the SonarQube server is reachable and supports Rust."""
    url = (
            env['SONAR_HOST_URL'].rstrip('/')
            + '/api/languages/list'
    )

    request = urllib.request.Request(
        url,
        headers={
            'Authorization': 'Bearer ' + env['SONAR_TOKEN'],
        },
    )

    try:
        with urllib.request.urlopen(
                request,
                timeout=SERVER_TIMEOUT,
        ) as response:
            languages = json.load(response).get('languages', [])

    except urllib.error.HTTPError as error:
        if error.code >= 500:
            raise SonarUnavailable(
                f'SonarQube returned HTTP {error.code}; '
                'the service may be starting or unavailable.'
            ) from None
        raise SystemExit(
            'SonarQube responded but rejected the language request; '
            'check the server URL and token.'
        ) from None
    except (urllib.error.URLError, TimeoutError):
        raise SonarUnavailable(
            'Cannot connect to SonarQube; check server availability '
            'and connectivity.'
        ) from None
    except ValueError:
        raise SystemExit(
            'SonarQube returned an invalid languages response.'
        ) from None

    if not any(
            language.get('key') == 'rust'
            for language in languages
    ):
        raise SystemExit(
            'SonarQube has no Rust analyzer. '
            'Install a compatible Rust analyzer before scanning/pushing.'
        )


def run_clippy(env, output):
    """Run Clippy for all supported project targets."""
    for name, command in CLIPPY_TARGETS:
        report_path = output / f'clippy-{name}.json'

        print(f'\nRunning Clippy: {name}', flush=True)

        with report_path.open('w', encoding='utf-8') as report:
            run(
                command + [
                    '--message-format=json',
                    '--',
                    '-D',
                    'warnings',
                ],
                env,
                stdout=report,
            )


def postgres_binary(name):
    """Find a PostgreSQL server utility without requiring it on PATH."""
    executable = shutil.which(name)
    if executable:
        return executable

    for bindir in sorted(
            Path('/usr/lib/postgresql').glob('*/bin'),
            reverse=True,
    ):
        candidate = bindir / name
        if candidate.is_file():
            return str(candidate)

    return None


@contextmanager
def disposable_coverage_database(env):
    """Start an isolated temporary PostgreSQL cluster for integration tests."""
    configured_url = env.get('SONAR_COVERAGE_DATABASE_URL')
    if configured_url:
        test_env = env.copy()
        test_env['CATALOG_V2_TEST_DATABASE_URL'] = configured_url
        test_env['CATALOG_V2_IMPORT_TEST_DATABASE_URL'] = configured_url
        yield test_env
        return

    initdb = postgres_binary('initdb')
    pg_ctl = postgres_binary('pg_ctl')
    if not initdb or not pg_ctl:
        raise SystemExit(
            'PostgreSQL initdb/pg_ctl are required for >80% coverage. '
            'Install PostgreSQL server tools or set '
            'SONAR_COVERAGE_DATABASE_URL to a disposable test database.'
        )

    with tempfile.TemporaryDirectory(
            prefix='rust-simple-sonar-pg-',
    ) as temporary:
        directory = Path(temporary)
        data = directory / 'data'
        sockets = directory / 'socket'
        sockets.mkdir()

        with socket.socket() as reservation:
            reservation.bind(('127.0.0.1', 0))
            port = reservation.getsockname()[1]

        username = getpass.getuser()
        password = secrets.token_urlsafe(32)
        password_file = directory / 'postgres-password'
        password_descriptor = os.open(
            password_file,
            os.O_CREAT | os.O_EXCL | os.O_WRONLY,
            0o600,
        )
        with os.fdopen(password_descriptor, 'w', encoding='utf-8') as password_stream:
            password_stream.write(password + '\n')
        init_result = subprocess.run(
            [
                initdb, '-D', str(data), '--auth-local=peer',
                '--auth-host=scram-sha-256', '--pwfile=' + str(password_file),
                                             '--username=' + username, '--no-locale', '--encoding=UTF8',
            ],
            cwd=ROOT,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
            timeout=COMMAND_TIMEOUT,
        )
        if init_result.returncode:
            raise SystemExit(
                'Could not initialize temporary PostgreSQL for coverage:\n'
                + init_result.stdout[-4000:]
            )

        log_root = ROOT / 'logs' / 'sonar'
        log_root.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(
                prefix='postgres-', suffix='.log', dir=log_root, delete=False,
        ) as log_file:
            log_path = Path(log_file.name)
        start_result = subprocess.run(
            [
                pg_ctl, '-D', str(data), '-l', str(log_path),
                '-o',
                f'-h 127.0.0.1 -p {port} -k {sockets}',
                '-w', 'start',
            ],
            cwd=ROOT,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
            timeout=60,
        )
        if start_result.returncode:
            log = log_path.read_text(encoding='utf-8') if log_path.exists() else ''
            raise SystemExit(
                'Could not start temporary PostgreSQL for coverage:\n'
                + start_result.stdout + log[-4000:]
            )

        test_env = env.copy()
        test_env['CATALOG_V2_TEST_DATABASE_URL'] = (
            f'postgresql://{quote(username)}:{quote(password)}'
            f'@127.0.0.1:{port}/postgres'
            '?sslmode=disable'
        )
        test_env['CATALOG_V2_IMPORT_TEST_DATABASE_URL'] = (
            test_env['CATALOG_V2_TEST_DATABASE_URL']
        )

        try:
            print(
                'Using an isolated temporary PostgreSQL cluster for '
                'database-backed coverage tests.',
                flush=True,
            )
            yield test_env
        finally:
            subprocess.run(
                [pg_ctl, '-D', str(data), '-m', 'fast', '-w', 'stop'],
                cwd=ROOT,
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.STDOUT,
                check=False,
                timeout=60,
            )


def remove_coverage_binaries(target_dir):
    """Delete instrumented executables and raw profiles from earlier runs."""
    for stale in target_dir.glob('*.profraw'):
        stale.unlink()
    for deps in target_dir.glob('*/deps'):
        for artifact in deps.iterdir():
            mode = artifact.lstat().st_mode
            executable = stat.S_ISREG(mode) and mode & stat.S_IXUSR
            if executable and not artifact.suffix:
                artifact.unlink()


def run_coverage(env, output):
    """Run Rust, Python and JavaScript coverage suites for SonarQube."""
    output.mkdir(parents=True, exist_ok=True)
    python_report = output / 'coverage-scripts-python.xml'
    javascript_report = output / 'coverage-scripts-js.lcov'
    for stale_report in (python_report, javascript_report):
        stale_report.unlink(missing_ok=True)

    # cargo-llvm-cov reports every instrumented binary in its target directory.
    # Test binaries left by earlier builds carry the same source lines with
    # zero counts and hide real coverage, so measure in a dedicated directory
    # and drop its executables; dependency artifacts stay cached.
    coverage_env = dict(env, CARGO_LLVM_COV_TARGET_DIR=str(COVERAGE_TARGET_DIR))
    remove_coverage_binaries(COVERAGE_TARGET_DIR)
    workspace = [
        'cargo', 'llvm-cov', '--locked', '--workspace', '--all-features',
        '--lcov', '--output-path', str(output / 'coverage-workspace.lcov'),
        '--', '--include-ignored',
    ]
    print('\nRunning Rust coverage: workspace and database integrations', flush=True)
    with disposable_coverage_database(coverage_env) as database_env:
        run(workspace, database_env)

    web_manifest = ['--manifest-path', 'apps/catalog-web/Cargo.toml']
    web_clean = ['cargo', 'llvm-cov', 'clean', '--workspace', *web_manifest]
    web = [
        'cargo', 'llvm-cov', '--locked', *web_manifest, '--lcov',
        '--output-path', str(output / 'coverage-web.lcov'),
    ]
    print('\nRunning Rust coverage: web', flush=True)
    run(web_clean, env)
    run(web, env)

    run_script_coverage(env, output, python_report, javascript_report)


def run_script_coverage(env, output, python_report, javascript_report):
    """Run browser-script unit suites and write Python XML and JavaScript LCOV."""
    coverage_file = output / '.coverage'
    for stale_data in output.glob('.coverage*'):
        stale_data.unlink(missing_ok=True)

    python_env = env.copy()
    python_env['COVERAGE_FILE'] = str(coverage_file)
    python_env['SONAR_COVERAGE_CHILDREN'] = '1'
    coverage_config = ROOT / '.coveragerc'
    python = coverage_python(env)
    if not python:
        raise SystemExit(coverage_install_message())
    print('\nRunning Python coverage: Catalog Web scripts', flush=True)
    run(
        [
            python, '-m', 'coverage', 'run', '--parallel-mode',
            '--rcfile', str(coverage_config), '-m', 'unittest',
            'discover', '-s', 'apps/catalog-web/tests/python',
        ],
        python_env,
    )
    run(
        [
            python, '-m', 'coverage', 'combine', '--rcfile', str(coverage_config),
            '--data-file', str(coverage_file), str(output),
        ],
        python_env,
    )
    run(
        [
            python, '-m', 'coverage', 'xml', '--rcfile', str(coverage_config),
            '--data-file', str(coverage_file), '-o', str(python_report),
        ],
        python_env,
    )

    web_dir = ROOT / 'apps' / 'catalog-web'
    c8 = web_dir / 'node_modules' / '.bin' / 'c8'
    javascript_report_dir = output / '.c8-report'
    javascript_data_dir = output / '.c8-data'
    shutil.rmtree(javascript_report_dir, ignore_errors=True)
    shutil.rmtree(javascript_data_dir, ignore_errors=True)
    print('\nRunning JavaScript coverage: Catalog Web scripts', flush=True)
    run(
        [
            str(c8), '--reporter=lcov', '--report-dir', str(javascript_report_dir),
            '--temp-directory', str(javascript_data_dir), '--include', 'scripts/**/*.mjs',
            'npm', 'test',
        ],
        env,
        cwd=web_dir,
    )
    generated_report = javascript_report_dir / 'lcov.info'
    if not generated_report.is_file():
        raise SystemExit('c8 did not produce the JavaScript LCOV report.')
    shutil.move(generated_report, javascript_report)


def scan(env):
    """Run coverage and Clippy checks, then submit the SonarQube analysis."""
    output = ROOT / 'logs' / 'sonar'
    output.mkdir(parents=True, exist_ok=True)

    run_coverage(env, output)
    run_clippy(env, output)

    print('\nStarting SonarQube scanner...', flush=True)

    # Coverage and Clippy may take long enough for the local service to stop.
    check_server(env)

    # SONAR_TOKEN is inherited from the environment.
    # Never expose it through command-line arguments.
    run(['sonar-scanner'], env)


def pre_push_scan(env):
    """Skip Sonar only when its service is unavailable after local checks pass."""
    try:
        scan(env)
    except SonarUnavailable as error:
        print(
            f'Warning: {error} Skipping SonarQube scan; '
            'local checks and tests passed.',
            flush=True,
        )
        return False
    except subprocess.CalledProcessError as error:
        command = error.cmd
        is_scanner = (
                isinstance(command, (list, tuple))
                and command
                and Path(command[0]).name == 'sonar-scanner'
        )
        # Exit code 3 is Sonar's failed Quality Gate and must remain a blocker.
        if is_scanner and error.returncode != 3:
            try:
                check_server(env)
            except SonarUnavailable as unavailable:
                print(
                    f'Warning: {unavailable} Skipping SonarQube scan; '
                    'local checks and tests passed.',
                    flush=True,
                )
                return False
        raise
    return True


def check_push():
    """Validate that the pushed commit matches the clean working tree."""
    updates = [
        line.split()
        for line in sys.stdin
        if line.strip()
    ]

    if any(len(row) != 4 for row in updates):
        raise SystemExit('Invalid pre-push ref input.')

    # Ignore deleted refs.
    updates = [
        row
        for row in updates
        if set(row[1]) != {'0'}
    ]

    if not updates:
        return False

    head = subprocess.check_output(
        ['git', 'rev-parse', 'HEAD'],
        cwd=ROOT,
        text=True,
    ).strip()

    if any(row[1] != head for row in updates):
        raise SystemExit(
            'Push only the checked-out HEAD so checks match the pushed code.'
        )

    dirty = subprocess.check_output(
        [
            'git',
            'status',
            '--porcelain',
            '--untracked-files=normal',
        ],
        cwd=ROOT,
        text=True,
    )

    if dirty:
        raise SystemExit(
            'Commit or stash pending changes before pushing; '
            'checks must match HEAD.'
        )

    return True


def validate_dependencies(
        env,
        require_scanner=True,
        require_coverage=True,
):
    """Ensure required executables are available."""
    commands = ['cargo']
    if require_coverage:
        commands.extend(['cargo-llvm-cov', 'node', 'npm'])
    if require_scanner:
        commands.append('sonar-scanner')
    for command in commands:
        if not shutil.which(command, path=env.get('PATH')):
            raise SystemExit(
                f'{command} is required and must be on PATH.'
            )
    if require_coverage:
        if not coverage_python(env):
            raise SystemExit(
                coverage_install_message()
            )
        if not (ROOT / 'apps' / 'catalog-web' / 'node_modules' / '.bin' / 'c8').is_file():
            raise SystemExit(
                'JavaScript c8 is required. Run `npm ci --prefix apps/catalog-web`.'
            )


def coverage_python(env):
    """Find the current or project virtualenv interpreter with coverage.py installed."""
    candidates = [
        sys.executable,
        str(ROOT / '.venv' / 'bin' / 'python'),
        str(ROOT / 'apps' / 'catalog-web' / '.venv' / 'bin' / 'python'),
    ]
    seen = set()
    for candidate in candidates:
        if candidate in seen or not Path(candidate).is_file():
            continue
        seen.add(candidate)
        try:
            result = subprocess.run(
                [candidate, '-c', 'import coverage'],
                cwd=ROOT,
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
                timeout=10,
            )
        except (OSError, subprocess.SubprocessError):
            continue
        if result.returncode == 0:
            return candidate
    return None


def coverage_install_message():
    return (
        'Python coverage.py is required. Install it in the active interpreter '
        'or create `.venv` and run '
        '`.venv/bin/python -m pip install -r apps/catalog-web/requirements-sonar.txt`.'
    )


def main():
    mode = sys.argv[1] if len(sys.argv) == 2 else ''

    if mode not in {'scan', 'coverage', 'check', 'hook'}:
        raise SystemExit(
            'Usage: python3 scripts/sonar.py scan|coverage|check|hook'
        )

    # Do not run checks when there is nothing to push.
    if mode == 'hook' and not check_push():
        return

    # Acquire the lock before starting any checks or analysis.
    with analysis_lock():
        if mode == 'hook':
            env = environment(require_sonar=False)
            validate_dependencies(
                env,
                require_scanner=False,
                require_coverage=False,
            )
            run(['make', 'check'], env)
            run(['make', 'test'], env)

            if not env.get('SONAR_HOST_URL') or env.get('SONAR_TOKEN', '') in {
                '', 'your_sonar_token',
            }:
                print(
                    'SonarQube is not configured; skipping the scan. '
                    'Local checks and tests passed.',
                    flush=True,
                )
                return

            try:
                check_server(env)
            except SonarUnavailable as error:
                print(
                    f'Warning: {error} Skipping SonarQube scan; '
                    'local checks and tests passed.',
                    flush=True,
                )
                return

            validate_dependencies(env)
            pre_push_scan(env)
            return

        env = environment(require_sonar=mode != 'coverage')
        validate_dependencies(
            env,
            require_scanner=mode != 'coverage',
            require_coverage=True,
        )

        if mode == 'coverage':
            run_coverage(env, ROOT / 'logs' / 'sonar')
            return

        check_server(env)

        if mode == 'check':
            run(['make', 'check'], env)
            run(['make', 'test'], env)

        scan(env)


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        print(
            f'Command failed with exit code {error.returncode}.',
            file=sys.stderr,
        )
        print(
            'Check failed; push is blocked.',
            file=sys.stderr,
        )
        sys.exit(error.returncode or 1)
    except SonarUnavailable as error:
        print(f'SonarQube unavailable: {error}', file=sys.stderr)
        sys.exit(1)
