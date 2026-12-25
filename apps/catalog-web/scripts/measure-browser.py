#!/usr/bin/env python3
"""Measure a release build against the browser runner's disposable API only.

Uses WebDriver/CDP through the existing ChromeDriver; requires no Python packages.
Results describe local static hosting, not production compression or latency.
"""
import gzip
import hashlib
import json
import os
import platform
import sqlite3
import statistics
import subprocess
import time
from datetime import datetime, timezone
from pathlib import Path
from urllib.request import Request, urlopen


def request(url, method="GET", body=None):
    data = None if body is None else json.dumps(body).encode()
    with urlopen(Request(url, data=data, method=method,
                         headers={"Content-Type": "application/json"}), timeout=60) as response:
        raw = response.read()
        return json.loads(raw) if raw else None
    return None


if os.environ.get("CATALOG_BDD_DISPOSABLE") != "1":
    raise SystemExit("Use test-browser.sh")
render_profile = os.environ.get("CATALOG_BDD_PROFILE_RENDER") == "1"
if os.environ.get("CATALOG_BDD_RELEASE") != "1" and not render_profile:
    raise SystemExit("Measure release builds only")
api_url = os.environ["CATALOG_BDD_API_URL"]
web_url = os.environ["CATALOG_WEB_BASE_URL"]
driver_url = os.environ["WEBDRIVER_URL"]
output = Path(os.environ["CATALOG_BDD_RUN_DIR"]).resolve()
database = Path(os.environ["CATALOG_BDD_SQLITE_PATH"]).resolve()
if database != output / "catalog.sqlite":
    raise SystemExit("Only the runner-owned SQLite DB is allowed")
token = str(time.time_ns())

for resource in ["categories", "tags", "customers", "products", "orders", "warehouses"]:
    count = request(f"{api_url}/api/v1/{resource}?per_page=1")["pagination"]["total"]
    if count != 0:
        raise SystemExit(f"Refusing to seed nonempty {resource}; use a fresh runner DB")

# Fixture setup uses one transaction, avoiding hundreds of fsyncs before measurement.
# API constraints/business writes are covered by contract/BDD suites separately.
# The API and the direct connection must both see an empty, runner-owned database.
with sqlite3.connect(f"file:{database}?mode=rw", uri=True, timeout=30) as connection:
    connection.execute("PRAGMA foreign_keys=ON")
    for resource in ["categories", "tags", "customers", "products", "orders", "warehouses"]:
        if connection.execute(f"SELECT COUNT(*) FROM {resource}").fetchone()[0] != 0:
            raise SystemExit(f"Refusing to seed nonempty {resource}; use a fresh runner DB")
    for index in range(1, 122):
        connection.execute("INSERT INTO categories(id,name) VALUES (?,?)",
                           (index, f"Measure category {index:03} {token}"))
        connection.execute("INSERT INTO tags(id,name) VALUES (?,?)", (index, f"Measure tag {index:03} {token}"))
        connection.execute("INSERT INTO customers(id,email,full_name,status) VALUES (?,?,?,'active')",
                           (index, f"m{index}-{token}@example.test", f"Measure customer {index:03}"))
        connection.execute(
            "INSERT INTO products(id,category_id,sku,name,price_vnd,status) VALUES (?,?,?,?,1000,'active')",
            (index, index, f"M-{index}-{token}", f"Measure product {index:03}"))
    for index in range(1, 13):
        connection.execute("INSERT INTO warehouses(id,code,name,status) VALUES (?,?,?,'active')",
                           (index, f"M-{index}-{token}", f"Measure warehouse {index:03}"))
    connection.execute(
        "INSERT INTO customer_addresses(id,customer_id,recipient_name,phone,address_line,city) "
        "VALUES (1,121,'Measure recipient','0901234567','Measure street','Da Nang')")
    for index in range(1, 122):
        connection.execute(
            "INSERT INTO orders(id,customer_id,warehouse_id,status,total_vnd,recipient_name,phone,address_line,city) "
            "VALUES (?,121,12,'draft',1000,'Measure recipient','0901234567','Measure street','Da Nang')",
            (index,))
        connection.execute(
            "INSERT INTO order_items(order_id,product_id,sku_snapshot,name_snapshot,unit_price_vnd,quantity) "
            "VALUES (?,121,?,'Measure product 121',1000,1)",
            (index, f"M-121-{token}"))
# Verify that the API is reading exactly the fixture DB before measuring UI.
for resource in ["categories", "tags", "customers", "products", "orders", "warehouses"]:
    expected = 12 if resource == "warehouses" else 121
    assert request(f"{api_url}/api/v1/{resource}?per_page=1")["pagination"]["total"] == expected
product = 121

args = ["--headless=new", "--disable-dev-shm-usage", "--window-size=1440,1000",
        "--enable-precise-memory-info"]
if os.environ.get("CATALOG_BDD_NO_SANDBOX") == "1":
    args.append("--no-sandbox")
chrome = {"args": args}
if os.environ.get("CHROME_BINARY"):
    chrome["binary"] = os.environ["CHROME_BINARY"]
session = request(driver_url + "/session", "POST", {"capabilities": {"alwaysMatch": {
    "browserName": "chrome", "goog:chromeOptions": chrome,
    "goog:loggingPrefs": {"browser": "ALL", "performance": "ALL"}}}})["value"]
base = driver_url + "/session/" + session["sessionId"]


def command(path, body):
    return request(base + path, "POST", body)["value"]


def cdp(cmd, params=None):
    return command("/goog/cdp/execute", {"cmd": cmd, "params": params or {}})


def js(script):
    return command("/execute/sync", {"script": script, "args": []})


samples = []
try:
    cdp("Network.enable")
    cdp("Page.addScriptToEvaluateOnNewDocument", {"source": """
      localStorage.setItem('catalog-locale','en');
      window.__measure={api:[],pending:0,last:performance.now(),errors:[]};
      window.__measuredWasmMemories=[];
      for(const key of ['instantiate','instantiateStreaming']) {
        const instantiate=WebAssembly[key]?.bind(WebAssembly);
        if(!instantiate) continue;
        WebAssembly[key]=async (...args)=>{
          const result=await instantiate(...args);
          const memory=(result.instance||result).exports?.memory;
          if(memory && !window.__measuredWasmMemories.includes(memory)) window.__measuredWasmMemories.push(memory);
          return result;
        };
      }
      addEventListener('error',e=>window.__measure.errors.push(e.message));
      addEventListener('unhandledrejection',e=>window.__measure.errors.push(String(e.reason)));
      const original=window.fetch;
      window.fetch=async (...args)=>{
        const url=new URL(typeof args[0]==='string'?args[0]:args[0].url,location.href);
        if(!url.pathname.startsWith('/api/'))return original(...args);
        const metrics=window.__measure;metrics.pending++;
        try {
          const response=await original(...args);
          const bytes=(await response.clone().arrayBuffer()).byteLength;
          metrics.api.push({path:url.pathname+url.search,status:response.status,bodyBytes:bytes});
          return response;
        } finally {metrics.pending--;metrics.last=performance.now();}
      };
    """})
    if render_profile:
        from render_profile import measure_render

        print(json.dumps(measure_render(cdp, js, command, web_url, output), indent=2))
        raise SystemExit(0)
    pages = [
        ("Dashboard", "/", "document.querySelectorAll('main article').length===4"),
        ("Products", "/products", "!!document.querySelector('main tbody tr')"),
        ("Orders", "/orders", "!!document.querySelector('main article dl')"),
        ("Create Product", "/products/new", "!!document.querySelector('[data-testid=field-name]')"),
        ("Edit Product", f"/products/{product}/edit",
         "document.querySelector('[data-testid=field-name]')?.value==='Measure product 121'"),
        ("Create Order", "/orders/new", "!!document.querySelector('main form')"),
    ]
    # DOM fields can mount before debounced relationship reads start, especially
    # when WASM startup is slow. A quiet interval alone would record zero reads.
    minimum_reads = {"Dashboard": 1, "Products": 2, "Orders": 1,
                     "Create Product": 3, "Edit Product": 6, "Create Order": 3}
    for page, path, ready in pages:
        for run in range(1, 6):
            for cache in ["cold", "warm"]:
                if cache == "cold":
                    cdp("Network.clearBrowserCache")
                command("/log", {"type": "performance"})
                command("/url", {"url": web_url + path})
                deadline = time.monotonic() + 40
                while not js(
                        f"return !!window.__measure && ({ready}) && window.__measure.api.length>={minimum_reads[page]} && window.__measure.pending===0 && performance.now()-window.__measure.last>500"):
                    if time.monotonic() > deadline:
                        raise RuntimeError(
                            f"{page} never became usable: {js('return document.querySelector(\"main\")?.innerText')}")
                    time.sleep(.05)
                measurement = js("""return {readyMs:performance.now(),
                  resources:performance.getEntriesByType('resource').map(r=>({name:r.name,transfer:r.transferSize,decoded:r.decodedBodySize})),
                  navigationTransferBytes:performance.getEntriesByType('navigation')[0]?.transferSize??0,
                  wasmLinearBytes:window.__measuredWasmMemories.reduce((sum,memory)=>sum+memory.buffer.byteLength,0),
                  heapBytes:performance.memory?.usedJSHeapSize??null,...window.__measure}""")
                events = [json.loads(entry["message"])["message"]
                          for entry in command("/log", {"type": "performance"})]
                api_reads = {event["params"]["requestId"] for event in events
                             if event["method"] == "Network.requestWillBeSent"
                             and event["params"]["request"]["method"] == "GET"
                             and event["params"]["request"]["url"].startswith(api_url + "/api/")}
                received = {event["params"]["requestId"]: event["params"]["encodedDataLength"]
                            for event in events if event["method"] == "Network.loadingFinished"
                            and event["params"]["requestId"] in api_reads}
                assert len(received) == len(measurement["api"]), "Incomplete API network events"
                measurement["apiEncodedBytes"] = int(sum(received.values()))
                assert measurement["wasmLinearBytes"] > 0, "WASM memory was not observed"
                errors = command("/log", {"type": "browser"})
                measurement["browserErrors"] = [entry for entry in errors if entry["level"] == "SEVERE"]
                assert not measurement["errors"] and not measurement["browserErrors"], measurement
                assert all(200 <= call["status"] < 300 for call in measurement["api"]), measurement
                samples.append({"page": page, "cache": cache, "run": run, **measurement})
                print(f"{page} {cache} {run}: {measurement['readyMs']:.0f} ms", flush=True)
finally:
    request(base, "DELETE")

summary = []
for page, _, _ in pages:
    for cache in ["cold", "warm"]:
        group = [sample for sample in samples if sample["page"] == page and sample["cache"] == cache]
        summary.append({"page": page, "cache": cache,
                        "medianMs": round(statistics.median(s["readyMs"] for s in group)),
                        "worstMs": round(max(s["readyMs"] for s in group)),
                        "apiRequests": [len(s["api"]) for s in group],
                        "medianApiBodyBytes": statistics.median(sum(c["bodyBytes"] for c in s["api"]) for s in group),
                        "medianApiEncodedBytes": statistics.median(s["apiEncodedBytes"] for s in group),
                        "medianResourceTransferBytes": statistics.median(
                            sum(r["transfer"] for r in s["resources"]) for s in group),
                        "medianNavigationTransferBytes": statistics.median(s["navigationTransferBytes"] for s in group),
                        "medianWasmLinearBytes": statistics.median(s["wasmLinearBytes"] for s in group),
                        "medianJsHeapBytes": statistics.median(s["heapBytes"] for s in group)})
bundles = [{"name": p.name, "sha256": hashlib.sha256(p.read_bytes()).hexdigest(), "rawBytes": p.stat().st_size,
            "gzip9Bytes": len(gzip.compress(p.read_bytes(), compresslevel=9, mtime=0)),
            "brotli11Bytes": int(subprocess.check_output(["node", "--input-type=module", "-e",
                                                          "import fs from 'node:fs'; import zlib from 'node:zlib'; console.log(zlib.brotliCompressSync(fs.readFileSync(process.argv[1]),{params:{[zlib.constants.BROTLI_PARAM_QUALITY]:11}}).length)",
                                                          str(p)], text=True))}
           for p in (output / "dist").glob("*.wasm")]
result = {"recordedAt": datetime.now(timezone.utc).isoformat(),
          "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
          "workingTree": subprocess.check_output(["git", "status", "--short"], text=True),
          "machine": platform.platform(), "browser": session["capabilities"]["browserVersion"],
          "backend": "disposable SQLite v1", "variant": os.environ.get("CATALOG_BDD_VARIANT", "lab"),
          "apiUrl": api_url, "webUrl": web_url,
          "prebuiltDist": os.environ.get("CATALOG_BDD_PREBUILT_DIST"),
          "dataset": {"categories": 121, "tags": 121, "customers": 121, "products": 121, "orders": 121,
                      "warehouses": 12},
          "method": "Full-document navigation; 500ms API quiet window included. Cold clears HTTP cache; warm immediately repeats. JS heap and allocated WASM linear buffers are separate, neither is process RSS. API decoded bodies and CDP loadingFinished encoded HTTP bytes are separate; CDP bytes exclude TCP/TLS overhead. Resource transfer excludes HTML navigation and API CORS sizes. Fetch/WASM instrumentation adds overhead. Shared host without CPU isolation. Python static host has no compression. No production latency or before/after claim.",
          "bundles": bundles, "summary": summary, "samples": samples}
(output / "browser-baseline.json").write_text(json.dumps(result, indent=2))
print(json.dumps({"summary": summary, "bundles": bundles}, indent=2))
