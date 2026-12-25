"""Diagnostic CPU sampling for real Leptos page-size changes on fixture data.

Called by measure-browser.py inside the isolated browser runner. Dev builds keep
WASM function names for attribution; sampled timings are not release latency.
"""
import json
import os
import time
from collections import Counter


def wait_for_rows(js, command, count):
    deadline = time.monotonic() + 30
    while not js(
            f"return document.querySelectorAll('main tbody tr').length==={count} && document.querySelector('main table')?.closest('[aria-busy]')?.getAttribute('aria-busy')==='false'"):
        assert time.monotonic() < deadline, f"Rows never settled at {count}"
        time.sleep(.01)
    command("/execute/async", {
        "script": "const done=arguments[arguments.length-1];requestAnimationFrame(()=>requestAnimationFrame(()=>done(null)))",
        "args": []})


def verify_same_id_update(js, command):
    original_id = js("return document.querySelector('main tbody tr td')?.textContent")
    js("""const original=window.fetch;
      window.fetch=async (...args)=>{
        const url=new URL(typeof args[0]==='string'?args[0]:args[0].url,location.href);
        const response=await original(...args);
        if(url.pathname==='/api/v1/products') {
          const page=await response.clone().json();
          if(page.data.length) page.data[0].name='Profile same-ID update';
          return new Response(JSON.stringify(page),{status:response.status,headers:{'Content-Type':'application/json'}});
        }
        return response;
      };return true""")
    js("history.pushState(null,'','/products?per_page=20');dispatchEvent(new PopStateEvent('popstate'));return true")
    wait_for_rows(js, command, 20)
    assert js("return document.querySelector('main tbody tr td')?.textContent") == original_id
    assert "Profile same-ID update" in js("return document.querySelector('main tbody tr')?.textContent")


def summarize_profile_samples(profile):
    nodes = {node["id"]: node for node in profile["nodes"]}
    parents = {child: node["id"] for node in profile["nodes"] for child in node.get("children", [])}
    self_us = Counter()
    clone_us = active_us = 0
    samples = profile.get("samples", [])
    for node_id, delta in zip(samples, profile.get("timeDeltas", [])):
        name = nodes[node_id]["callFrame"]["functionName"]
        self_us[name] += delta
        if name not in {"(idle)", "(root)", "(program)"}:
            active_us += delta
        current = node_id
        while current in nodes:
            function = nodes[current]["callFrame"]["functionName"].lower()
            if "serde_json" in function and "clone" in function:
                clone_us += delta
                break
            if current not in parents:
                break
            current = parents[current]
    return samples, self_us, clone_us, active_us


def measure_render(cdp, js, command, web_url, output):
    command("/url", {"url": web_url + "/products?per_page=100"})
    wait_for_rows(js, command, 100)
    cdp("Profiler.enable")
    cdp("Profiler.setSamplingInterval", {"interval": 100})
    cdp("Profiler.start")
    transitions = []
    for index in range(20):
        count = 20 if index % 2 == 0 else 100
        started = time.monotonic()
        js(f"history.pushState(null,'','/products?per_page={count}');dispatchEvent(new PopStateEvent('popstate'));return true")
        wait_for_rows(js, command, count)
        transitions.append({"rows": count, "wallMs": round((time.monotonic() - started) * 1000, 2)})
    profile = cdp("Profiler.stop")["profile"]
    (output / "render.cpuprofile").write_text(json.dumps(profile))

    verify_same_id_update(js, command)
    samples, self_us, clone_us, active_us = summarize_profile_samples(profile)
    report = {
        "mode": "release" if os.environ.get("CATALOG_BDD_RELEASE") == "1" else "dev",
        "method": "20 URL-driven page-size transitions 100/20 rows; real GET and Leptos render; two animation frames after rows settle; CDP CPU sampling at 100us. Shared host, instrumentation overhead, not a release latency benchmark.",
        "sampleCount": len(samples), "activeSampledMs": round(active_us / 1000, 2),
        "serdeJsonCloneInclusiveMs": round(clone_us / 1000, 2),
        "cloneShareOfActiveSamples": round(clone_us / active_us, 4) if active_us else None,
        "sameIdCellUpdate": True, "transitions": transitions,
        "topSelfMs": [{"function": name, "ms": round(duration / 1000, 2)}
                      for name, duration in self_us.most_common(25)],
        "profile": str(output / "render.cpuprofile"),
    }
    (output / "render-profile.json").write_text(json.dumps(report, indent=2))
    return report
