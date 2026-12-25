#!/usr/bin/env python3
"""Check the shipped nginx configuration using an isolated local nginx process."""
import argparse
import gzip
import json
import os
import shutil
import signal
import socket
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

INDEX_FILE = "index.html"
WEB_ROOT = Path(__file__).resolve().parents[1]

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("directory", type=Path, help="Trunk release dist directory")
parser.add_argument("--port", type=int, default=8813)
args = parser.parse_args()
root = args.directory.resolve()
if not root.is_relative_to(WEB_ROOT):
    parser.error(f"release directory must be inside {WEB_ROOT}")
if any(ord(character) < 32 or ord(character) == 127 for character in str(root)):
    parser.error("release directory path cannot contain control characters")


def dist_file(relative_path):
    relative = Path(relative_path)
    if relative.is_absolute() or ".." in relative.parts:
        raise SystemExit(f"Dist asset path escapes release directory: {relative_path}")
    candidate = (root / relative).resolve()
    if not candidate.is_relative_to(root):
        raise SystemExit(f"Dist asset path escapes release directory: {relative_path}")
    return candidate


index_path = dist_file(INDEX_FILE)
assert index_path.is_file(), "Build a release dist first"
assert "livereload" not in index_path.read_text().lower(), "Release index must not include livereload"
wasm = dist_file(next(root.glob("*_bg.wasm")).name)
nginx = shutil.which("nginx")
assert nginx, "Install nginx to run hosting acceptance"
with socket.socket() as sock:
    sock.bind(("127.0.0.1", args.port))
log_root = WEB_ROOT.parents[1] / "logs" / "web" / "hosting"
log_root.mkdir(parents=True, exist_ok=True)
run = Path(tempfile.mkdtemp(prefix="run.", dir=log_root))
template = Path(__file__).resolve().parent.parent.joinpath("deploy/nginx.conf").read_text()
quoted_root = str(root).replace("\\", "\\\\").replace('"', '\\"')
server = template.replace("listen 8080;", f"listen 127.0.0.1:{args.port};")
server = server.replace("root /srv/catalog-web;", f'root "{quoted_root}";')
configuration = f"""daemon off;
pid {run}/nginx.pid;
error_log "{run}/error.log";
events {{ worker_connections 128; }}
http {{
  access_log off;
  client_body_temp_path {run}/client-body;
  proxy_temp_path {run}/proxy;
  fastcgi_temp_path {run}/fastcgi;
  uwsgi_temp_path {run}/uwsgi;
  scgi_temp_path {run}/scgi;
  {server}
}}
"""
config = run / "nginx.conf"
config_descriptor = os.open(
    config,
    os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_NOFOLLOW", 0),
    0o600,
)
with os.fdopen(config_descriptor, "w", encoding="utf-8") as config_file:
    config_file.write(configuration)
command = [nginx, "-p", str(run) + "/", "-c", str(config)]
subprocess.run(command + ["-t"], check=True)
process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def get(path, compressed=False):
    headers = {"Accept-Encoding": "gzip" if compressed else "identity"}
    try:
        response = urlopen(Request(f"http://127.0.0.1:{args.port}{path}", headers=headers), timeout=5)
    except HTTPError as error:
        response = error
    with response:
        return response.status, response.headers, response.read()


checks = []
try:
    deadline = time.monotonic() + 10
    while True:
        try:
            get("/index.html")
            break
        except URLError:
            assert process.poll() is None, f"nginx exited; inspect {run}"
            assert time.monotonic() < deadline, f"nginx did not start; inspect {run}"
            time.sleep(.1)
    index = index_path.read_bytes()
    for path in ["/", "/index.html", "/products/121/edit", "/orders/121"]:
        status, headers, body = get(path)
        assert status == 200 and body == index, path
        assert "no-cache" in headers.get("Cache-Control", ""), (path, headers)
        assert headers.get("X-Content-Type-Options") == "nosniff"
        checks.append(f"SPA + revalidation: {path}")
    for path in ["/locales/manifest.json", "/locales/en.ftl"]:
        status, headers, body = get(path)
        assert status == 200 and "no-cache" in headers.get("Cache-Control", ""), path
        assert body == dist_file(path.lstrip("/")).read_bytes()
        checks.append(f"Locale revalidation: {path}")
    status, headers, body = get("/" + wasm.name, compressed=True)
    assert status == 200 and headers.get("Content-Type") == "application/wasm"
    assert headers.get("Content-Encoding") == "gzip"
    assert "Accept-Encoding" in headers.get("Vary", "")
    assert "immutable" in headers.get("Cache-Control", "")
    assert gzip.decompress(body) == wasm.read_bytes()
    checks.append(f"WASM MIME + gzip + immutable: {wasm.name}")
    for asset in list(root.glob("*.js")) + list(root.glob("*.css")):
        asset_path = dist_file(asset.name)
        status, headers, body = get("/" + asset_path.name)
        assert status == 200 and body == asset_path.read_bytes()
        assert "immutable" in headers.get("Cache-Control", ""), asset.name
        assert headers.get("X-Content-Type-Options") == "nosniff"
        checks.append(f"Hashed asset cache: {asset.name}")
    for path in ["/missing-0000000000000000_bg.wasm", "/missing.js", "/locales/missing.ftl", "/api/v1/products"]:
        status, headers, body = get(path)
        assert status == 404 and body != index, path
        assert "immutable" not in headers.get("Cache-Control", ""), path
        checks.append(f"Real 404 without immutable cache: {path}")
    report = {"nginx": subprocess.run([nginx, "-v"], capture_output=True, text=True).stderr.strip(),
              "directory": str(root), "runDirectory": str(run), "checks": checks}
    (run / "hosting-check.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))
finally:
    process.send_signal(signal.SIGQUIT)
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        process.terminate()
        process.wait(timeout=5)
