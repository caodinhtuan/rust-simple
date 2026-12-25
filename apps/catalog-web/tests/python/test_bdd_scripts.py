import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from urllib.error import HTTPError, URLError
from urllib.request import urlopen


ROOT = Path(__file__).resolve().parents[4]
SCRIPT_DIR = ROOT / "apps" / "catalog-web" / "scripts"


def run_script(script, *arguments, input_text=None, env=None):
    child_env = os.environ.copy()
    if env:
        child_env.update(env)
    command = [sys.executable]
    if child_env.get("SONAR_COVERAGE_CHILDREN") == "1":
        command.extend([
            "-m", "coverage", "run", "--parallel-mode",
            "--rcfile", str(ROOT / ".coveragerc"),
        ])
    command.extend([str(SCRIPT_DIR / script), *arguments])
    return subprocess.run(
        command,
        cwd=ROOT,
        env=child_env,
        input=input_text,
        capture_output=True,
        text=True,
        check=False,
    )


class BddScriptTests(unittest.TestCase):
    def test_bdd_env_outputs_only_allowlisted_values(self):
        with tempfile.TemporaryDirectory(dir=ROOT) as temporary:
            config = Path(temporary) / ".env"
            config.write_text(
                'export CATALOG_BDD_API_URL="http://127.0.0.1:3303"\n'
                'SECRET_KEY=do-not-print\n'
                'CHROME_BINARY=/usr/bin/chrome\n',
                encoding="utf-8",
            )
            result = run_script("bdd-env.py", str(config))
        self.assertEqual(result.returncode, 0)
        self.assertEqual(
            result.stdout.splitlines(),
            [
                "CATALOG_BDD_API_URL=http://127.0.0.1:3303",
                "CHROME_BINARY=/usr/bin/chrome",
            ],
        )
        self.assertNotIn("do-not-print", result.stdout)

    def test_bdd_env_rejects_unquoted_spaces_and_invalid_names(self):
        with tempfile.TemporaryDirectory(dir=ROOT) as temporary:
            config = Path(temporary) / ".env"
            config.write_text("CATALOG_BDD_URL=two words\n", encoding="utf-8")
            result = run_script("bdd-env.py", str(config))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Quote BDD values containing spaces", result.stderr)

    def test_bdd_env_rejects_config_outside_repository(self):
        with tempfile.TemporaryDirectory() as temporary:
            config = Path(temporary) / ".env"
            config.write_text("CATALOG_BDD_API_URL=http://127.0.0.1\n", encoding="utf-8")
            result = run_script("bdd-env.py", str(config))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("must be inside the repository", result.stderr)

    def test_profile_orders_rejects_output_outside_temporary_directory(self):
        script = ROOT / "apps" / "catalog-api" / "scripts" / "profile-orders.py"
        env = dict(os.environ, CATALOG_V2_PROFILE_DATABASE_URL="")
        result = subprocess.run(
            [sys.executable, str(script), "--output", str(ROOT / "report.json")],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--output must stay inside the temporary directory", result.stderr)

    def test_bdd_ports_selects_distinct_available_ports(self):
        result = run_script("bdd-ports.py", "select", "", "")
        self.assertEqual(result.returncode, 0, result.stderr)
        api_port, web_port = map(int, result.stdout.split())
        self.assertNotEqual(api_port, web_port)
        self.assertTrue(1 <= api_port <= 65535)
        self.assertTrue(1 <= web_port <= 65535)

    def test_bdd_ports_checks_and_selects_an_explicit_driver_port(self):
        selected = run_script("bdd-ports.py", "select", "", "")
        api_port, web_port = map(int, selected.stdout.split())
        check = run_script("bdd-ports.py", "check", str(api_port), str(web_port))
        self.assertEqual(check.returncode, 0, check.stderr)
        with socket.socket() as reservation:
            reservation.bind(("127.0.0.1", 0))
            driver_port = reservation.getsockname()[1]
        driver = run_script(
            "bdd-ports.py", "driver", str(api_port), str(web_port), str(driver_port)
        )
        self.assertEqual(driver.returncode, 0, driver.stderr)
        self.assertEqual(int(driver.stdout), driver_port)

    def test_bdd_ports_rejects_duplicate_and_unavailable_ports(self):
        duplicate = run_script("bdd-ports.py", "check", "3303", "3303")
        self.assertNotEqual(duplicate.returncode, 0)
        with socket.socket() as occupied:
            occupied.bind(("127.0.0.1", 0))
            port = occupied.getsockname()[1]
            unavailable = run_script("bdd-ports.py", "select", str(port), "")
        self.assertNotEqual(unavailable.returncode, 0)
        self.assertIn("unavailable", unavailable.stderr)

    def test_bdd_postgres_creates_and_drops_only_runner_owned_schema(self):
        with tempfile.TemporaryDirectory() as temporary:
            fake_bin = Path(temporary) / "bin"
            fake_bin.mkdir()
            psql = fake_bin / "psql"
            psql.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
            psql.chmod(0o755)
            env = {
                "CATALOG_V2_TEST_DATABASE_URL": "postgresql://test:test@127.0.0.1/testdb?schema=old",
                "PATH": f"{fake_bin}:{os.environ.get('PATH', '')}",
            }
            created = run_script("bdd-postgres.py", "create", env=env)
            self.assertEqual(created.returncode, 0, created.stderr)
            schema = created.stdout.strip()
            self.assertRegex(schema, r"^catalog_bdd_[a-f0-9]{32}$")
            dropped = run_script("bdd-postgres.py", "drop", schema, env=env)
            self.assertEqual(dropped.returncode, 0, dropped.stderr)

    def test_bdd_postgres_refuses_unconfigured_database_and_unowned_schema(self):
        missing = run_script(
            "bdd-postgres.py", "create", env={"CATALOG_V2_TEST_DATABASE_URL": ""}
        )
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("disposable PostgreSQL", missing.stderr)
        invalid = run_script(
            "bdd-postgres.py", "drop", "public",
            env={"CATALOG_V2_TEST_DATABASE_URL": "postgresql://test@127.0.0.1/testdb"},
        )
        self.assertNotEqual(invalid.returncode, 0)
        self.assertIn("Refusing schema not owned by BDD", invalid.stderr)

    def test_serve_bdd_returns_spa_fallback_and_real_asset_404(self):
        with tempfile.TemporaryDirectory() as temporary, tempfile.TemporaryDirectory() as outside:
            root = Path(temporary)
            (root / "index.html").write_text("catalog shell", encoding="utf-8")
            (root / "extensionless-secret").write_text("not a route", encoding="utf-8")
            outside_asset = Path(outside) / "private.txt"
            outside_asset.write_text("outside dist secret", encoding="utf-8")
            (root / "linked.txt").symlink_to(outside_asset)
            with socket.socket() as reservation:
                reservation.bind(("127.0.0.1", 0))
                port = reservation.getsockname()[1]
            env = os.environ.copy()
            coverage_enabled = env.get("SONAR_COVERAGE_CHILDREN") == "1"
            command = [sys.executable]
            if coverage_enabled:
                command.extend([
                    "-m", "coverage", "run", "--parallel-mode",
                    "--rcfile", str(ROOT / ".coveragerc"),
                ])
            command.extend([str(SCRIPT_DIR / "serve-bdd.py"), str(root), "--port", str(port)])
            process = subprocess.Popen(
                command,
                cwd=ROOT,
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    try:
                        with urlopen(f"http://127.0.0.1:{port}/products/1", timeout=1) as response:
                            self.assertEqual(response.read(), b"catalog shell")
                        break
                    except URLError:
                        if process.poll() is not None:
                            self.fail("Static test server exited before it accepted requests")
                        time.sleep(0.02)
                else:
                    self.fail("Static test server did not start")
                with urlopen(f"http://127.0.0.1:{port}/extensionless-secret", timeout=1) as response:
                    self.assertEqual(response.read(), b"catalog shell")
                with self.assertRaises(HTTPError) as missing:
                    urlopen(f"http://127.0.0.1:{port}/missing.js", timeout=1)
                self.assertEqual(missing.exception.code, 404)
                with self.assertRaises(HTTPError) as traversal:
                    urlopen(f"http://127.0.0.1:{port}/%2e%2e/private.txt", timeout=1)
                self.assertEqual(traversal.exception.code, 404)
                self.assertNotIn(b"outside dist secret", traversal.exception.read())
                with self.assertRaises(HTTPError) as escaped:
                    urlopen(f"http://127.0.0.1:{port}/linked.txt", timeout=1)
                self.assertEqual(escaped.exception.code, 404)
                self.assertNotIn(b"outside dist secret", escaped.exception.read())
                with self.assertRaises(HTTPError) as api:
                    urlopen(f"http://127.0.0.1:{port}/api/v1/products", timeout=1)
                self.assertEqual(api.exception.code, 404)
            finally:
                process.send_signal(2)
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=3)

    def test_check_hosting_rejects_dist_paths_outside_web_root(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = run_script("check-hosting.py", temporary)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("release directory must be inside", result.stderr)

    def test_check_hosting_rejects_symlinked_asset_outside_dist(self):
        web_root = ROOT / "apps" / "catalog-web"
        with tempfile.TemporaryDirectory(dir=web_root) as temporary:
            dist = Path(temporary)
            (dist / "index.html").write_text("<main>release</main>", encoding="utf-8")
            with tempfile.NamedTemporaryFile(suffix="_bg.wasm") as outside_asset:
                (dist / "app_bg.wasm").symlink_to(outside_asset.name)
                result = run_script("check-hosting.py", str(dist))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Dist asset path escapes release directory", result.stderr)

    def test_diagnostic_scripts_reject_missing_inputs_without_starting_services(self):
        with tempfile.TemporaryDirectory(dir=ROOT / "apps" / "catalog-web") as temporary:
            empty_dist = Path(temporary)
            hosting = run_script("check-hosting.py", str(empty_dist))
        self.assertNotEqual(hosting.returncode, 0)
        self.assertIn("Build a release dist first", hosting.stderr)

        invalid_variant = run_script("compare-release-profiles.py", "--variants", "unknown")
        self.assertNotEqual(invalid_variant.returncode, 0)
        self.assertIn("invalid choice", invalid_variant.stderr)

        traversal_variant = run_script(
            "compare-release-profiles.py", "--variants", "../../outside"
        )
        self.assertNotEqual(traversal_variant.returncode, 0)
        self.assertIn("invalid choice", traversal_variant.stderr)

        measurement = run_script(
            "measure-browser.py",
            env={
                "CATALOG_BDD_DISPOSABLE": "",
                "CATALOG_BDD_PROFILE_RENDER": "",
                "CATALOG_BDD_RELEASE": "",
            },
        )
        self.assertNotEqual(measurement.returncode, 0)
        self.assertIn("Use test-browser.sh", measurement.stderr)


if __name__ == "__main__":
    unittest.main()
