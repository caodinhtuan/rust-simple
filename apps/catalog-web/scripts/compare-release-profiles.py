#!/usr/bin/env python3
"""Compare individual Cargo release settings without changing Cargo.toml.

Each variant has a fresh target directory and a separate dist. Cold-target and
cached-target build times are reported separately; this is a shared-host probe.
"""
import argparse
import gzip
import hashlib
import json
import os
import platform
import subprocess
import tempfile
import time
from pathlib import Path

web = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--api-url", default="http://127.0.0.1:3333")
parser.add_argument("--output-dir", type=Path, help="private output directory inside the system temporary directory")
parser.add_argument("--variants", nargs="+", choices=["baseline", "opt-size", "thin-lto", "codegen-1", "strip-symbols"],
                    default=["baseline", "opt-size", "thin-lto", "codegen-1", "strip-symbols"])
args = parser.parse_args()
temporary_root = Path(tempfile.gettempdir()).resolve()
if args.output_dir is None:
    run = Path(tempfile.mkdtemp(prefix="catalog-release-profiles.")).resolve()
else:
    run = args.output_dir.resolve()
    if not run.is_relative_to(temporary_root) or run == temporary_root:
        parser.error("--output-dir must stay inside a dedicated temporary directory")
    run.mkdir(mode=0o700, parents=True, exist_ok=True)
    run.chmod(0o700)
if run.stat().st_mode & 0o077:
    raise SystemExit("Release profile output directory must be private")
log_root = web.parents[1] / "logs" / "web" / "release-profiles"
log_root.mkdir(parents=True, exist_ok=True)
log_dir = Path(tempfile.mkdtemp(prefix="run.", dir=log_root))
print(f"Build logs: {log_dir}", flush=True)
REPORT_FILENAME = "release-profiles.json"
print(f"Release comparison: {run}", flush=True)
settings = {
    "baseline": {},
    "opt-size": {"CARGO_PROFILE_RELEASE_OPT_LEVEL": "z"},
    "thin-lto": {"CARGO_PROFILE_RELEASE_LTO": "thin"},
    "codegen-1": {"CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1"},
    "strip-symbols": {"CARGO_PROFILE_RELEASE_STRIP": "symbols"},
}


def write_report(value):
    report_path = run / REPORT_FILENAME
    if report_path.parent != run or report_path.name != REPORT_FILENAME:
        raise SystemExit("Release profile report path escaped its private output directory")
    descriptor = os.open(
        report_path,
        os.O_WRONLY | os.O_CREAT | os.O_TRUNC | getattr(os, "O_NOFOLLOW", 0),
        0o600,
    )
    with os.fdopen(descriptor, "w", encoding="utf-8") as report_file:
        json.dump(value, report_file, indent=2)
        report_file.write("\n")


def fingerprint():
    paths = list(web.joinpath("src").rglob("*.rs"))
    paths += list(web.joinpath("public/locales").glob("*"))
    paths += [web / name for name in
              ["Cargo.toml", "Cargo.lock", "build.rs", "index-admin.html", "Trunk.toml", "tailwind.generated.css"]]
    digest = hashlib.sha256()
    for path in sorted(paths):
        if path.is_file():
            digest.update(str(path.relative_to(web)).encode())
            digest.update(path.read_bytes())
    return digest.hexdigest()


source = fingerprint()
environment = dict(os.environ)
for variable in ["CARGO_PROFILE_RELEASE_OPT_LEVEL", "CARGO_PROFILE_RELEASE_LTO",
                 "CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "CARGO_PROFILE_RELEASE_STRIP"]:
    environment.pop(variable, None)
environment.pop("NO_COLOR", None)
environment["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "3"
environment["CATALOG_API_URL"] = args.api_url
environment["CARGO_BUILD_JOBS"] = environment.get("CARGO_BUILD_JOBS", "2")
report = {
    "sourceSha256": source, "apiUrl": args.api_url, "machine": platform.platform(),
    "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
    "trunk": subprocess.check_output(["trunk", "--version"], text=True).strip(),
    "method": "Base opt-level=3; one Cargo setting per variant; fresh independent target dirs; cold-target then cached-target build. Trunk wasm-opt z stays fixed. Shared host/OS cache, no CPU isolation. Build/bundle results require browser acceptance before adoption.",
    "variants": [],
}
variants = list(dict.fromkeys(["baseline"] + args.variants))
for name in variants:
    env = environment | settings[name] | {"CARGO_TARGET_DIR": str(run / "target" / name)}
    dist = run / "dist" / name
    build = ["trunk", "build", "index-admin.html", "--release", "--no-default-features", "--dist", str(dist)]
    timings = {}
    hashes = []
    failure = None
    for mode in ["cold-target", "cached-target"]:
        assert fingerprint() == source, "Source changed during comparison; do not mix measurements"
        print(f"Building {name}: {mode}", flush=True)
        started = time.monotonic()
        log_path = log_dir / f"{name}-{mode}.log"
        with log_path.open("w") as log:
            completed = subprocess.run(build, cwd=web, env=env, stdout=log, stderr=subprocess.STDOUT)
        timings[mode] = round(time.monotonic() - started, 2)
        assert fingerprint() == source, "Source changed while building"
        if completed.returncode:
            failure = {"name": name, "settings": settings[name], "status": "BUILD_FAILED",
                       "buildSeconds": timings, "exitCode": completed.returncode,
                       "log": str(log_path)}
            break
        wasm, = dist.glob("*.wasm")
        hashes.append(hashlib.sha256(wasm.read_bytes()).hexdigest())
    if failure:
        report["variants"].append(failure)
        write_report(report)
        print(json.dumps(failure), flush=True)
        continue
    assert hashes[0] == hashes[1], "Cached build produced a different WASM"
    body = wasm.read_bytes()
    brotli = int(subprocess.check_output(["node", "--input-type=module", "-e",
                                          "import fs from 'node:fs';import z from 'node:zlib';console.log(z.brotliCompressSync(fs.readFileSync(process.argv[1]),{params:{[z.constants.BROTLI_PARAM_QUALITY]:11}}).length)",
                                          str(wasm)], text=True))
    result = {"name": name, "settings": settings[name], "buildSeconds": timings,
              "rawBytes": len(body), "gzip9Bytes": len(gzip.compress(body, compresslevel=9, mtime=0)),
              "brotli11Bytes": brotli, "wasmSha256": hashes[0], "dist": str(dist)}
    report["variants"].append(result)
    write_report(report)
    print(json.dumps(result), flush=True)
