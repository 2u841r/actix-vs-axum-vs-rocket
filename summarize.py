"""Turn bench.sh results/*.json into a markdown table."""

import json
import re
import sys
from pathlib import Path

out = Path(sys.argv[1] if len(sys.argv) > 1 else "results")
rows = []
for f in sorted(out.glob("*.json")):
    m = re.match(r"(.+)_(\d)cpu_(get|post)_c(\d+)$", f.stem)
    if not m:
        continue
    app, ncpu, method, conc = m.groups()
    d = json.loads(f.read_text())
    s = d["summary"]
    ok = sum(d.get("statusCodeDistribution", {}).values())
    errors = sum(v for k, v in d.get("errorDistribution", {}).items() if "deadline" not in k)
    non2xx = sum(v for k, v in d.get("statusCodeDistribution", {}).items() if not k.startswith("2"))
    p = d["latencyPercentiles"]
    mem_file = f.with_suffix(".mem")
    mem = int(mem_file.read_text()) / 2**20 if mem_file.exists() else float("nan")
    idle_file = out / f"{app}_{ncpu}cpu_idle.mem"
    idle = int(idle_file.read_text()) / 2**20 if idle_file.exists() else float("nan")
    ms = lambda v: f"{v * 1000:.2f}" if v is not None else "-"
    rows.append({
        "key": (int(ncpu), method != "get", int(conc), app),
        "line": f"| {ncpu} | {method.upper()} | {conc} | {app.removesuffix('-api')} "
                f"| {ok / s['total']:,.0f} | {ms(p['p50'])} | {ms(p['p99'])} "
                f"| {errors + non2xx} | {idle:.1f} | {mem:.1f} |",
    })

print("| CPU | Method | Conc | Framework | Req/s | p50 ms | p99 ms | Errors | Idle MB | Peak MB |")
print("|---|---|---|---|---|---|---|---|---|---|")
for r in sorted(rows, key=lambda r: r["key"]):
    print(r["line"])
