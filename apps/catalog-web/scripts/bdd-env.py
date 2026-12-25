#!/usr/bin/env python3
"""Read BDD settings from dotenv without executing shell or loading app secrets."""
import re
import shlex
import sys
from pathlib import Path

repository_root = Path(__file__).resolve().parents[3]
configs = [(Path(sys.argv[1]), False)]
if len(sys.argv) > 2:
    # Import only the explicitly named disposable test URL from the API env.
    configs.append((Path(sys.argv[2]), True))
for config, test_database_only in configs:
    path = config.expanduser().resolve()
    if not path.is_relative_to(repository_root):
        raise SystemExit(f"BDD config must be inside the repository: {path}")
    if not path.is_file():
        continue
    for number, line in enumerate(path.read_text().splitlines(), 1):
        line = line.strip()
        if line.startswith("export "):
            line = line[7:].lstrip()
        key, separator, value = line.partition("=")
        key = key.strip()
        allowed = (key == "CATALOG_V2_TEST_DATABASE_URL" if test_database_only else
                   key.startswith("CATALOG_BDD_") or
                   key in {"CHROMEDRIVER_BIN", "CHROME_BINARY", "RUST_BACKTRACE"})
        if not separator or not allowed:
            continue
        if not re.fullmatch(r"[A-Z][A-Z0-9_]*", key):
            raise SystemExit(f"Invalid BDD variable name at {path}:{number}")
        try:
            parts = shlex.split(value, comments=True)
        except ValueError:
            raise SystemExit(f"Invalid quoting in BDD config at {path}:{number}") from None
        if len(parts) > 1 or any("\n" in part or "\r" in part for part in parts):
            raise SystemExit(f"Quote BDD values containing spaces at {path}:{number}")
        print(f"{key}={parts[0] if parts else ''}")
