import contextlib
import importlib.util
import io
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[4]
SPEC = importlib.util.spec_from_file_location("sonar_script", ROOT / "scripts" / "sonar.py")
sonar_script = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(sonar_script)


class SonarPrePushTests(unittest.TestCase):
    def test_service_unavailable_after_local_checks_skips_scan(self):
        output = io.StringIO()
        with patch.object(
            sonar_script,
            "scan",
            side_effect=sonar_script.SonarUnavailable("Cannot connect to SonarQube."),
        ), contextlib.redirect_stdout(output):
            result = sonar_script.pre_push_scan({})

        self.assertFalse(result)
        self.assertIn("local checks and tests passed", output.getvalue())

    def test_quality_gate_failure_remains_a_blocker(self):
        failure = subprocess.CalledProcessError(3, ["sonar-scanner"])
        with patch.object(sonar_script, "scan", side_effect=failure), patch.object(
            sonar_script, "check_server"
        ) as check_server:
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                sonar_script.pre_push_scan({})

        self.assertEqual(raised.exception.returncode, 3)
        check_server.assert_not_called()

    def test_scanner_connection_error_skips_only_when_service_is_now_down(self):
        failure = subprocess.CalledProcessError(1, ["sonar-scanner"])
        output = io.StringIO()
        with patch.object(sonar_script, "scan", side_effect=failure), patch.object(
            sonar_script,
            "check_server",
            side_effect=sonar_script.SonarUnavailable("Cannot connect to SonarQube."),
        ), contextlib.redirect_stdout(output):
            result = sonar_script.pre_push_scan({})

        self.assertFalse(result)
        self.assertIn("Skipping SonarQube scan", output.getvalue())

    def test_scanner_failure_remains_a_blocker_when_service_is_reachable(self):
        failure = subprocess.CalledProcessError(1, ["sonar-scanner"])
        with patch.object(sonar_script, "scan", side_effect=failure), patch.object(
            sonar_script, "check_server", return_value=None
        ):
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                sonar_script.pre_push_scan({})

        self.assertEqual(raised.exception.returncode, 1)

    def test_other_command_failures_remain_blockers(self):
        failure = subprocess.CalledProcessError(1, ["cargo", "clippy"])
        with patch.object(sonar_script, "scan", side_effect=failure):
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                sonar_script.pre_push_scan({})

        self.assertEqual(raised.exception.cmd, ["cargo", "clippy"])


if __name__ == "__main__":
    unittest.main()
