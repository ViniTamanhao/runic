"""Wayland replay with Rune devtools or tooling. Compare process CPU and DRM engine time with effects off/on."""
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time


def sample(pid):
    proc = Path(f"/proc/{pid}")
    stat = (proc / "stat").read_text(encoding="utf-8").rsplit(")", 1)[1].split()
    cpu = (int(stat[11]) + int(stat[12])) / os.sysconf("SC_CLK_TCK")
    clients = {}
    for fd in (proc / "fdinfo").iterdir():
        try:
            fields = dict(line.split(":", 1) for line in fd.read_text(encoding="utf-8").splitlines() if ":" in line)
        except FileNotFoundError:
            continue
        if "drm-engine-gfx" in fields:
            clients[fields["drm-client-id"]] = int(fields["drm-engine-gfx"].split()[0])
    return time.monotonic(), cpu, sum(clients.values()) / 1e9 if clients else None


def replay(binary, enabled):
    with tempfile.TemporaryDirectory() as home, tempfile.TemporaryFile() as log:
        env = dict(os.environ, XDG_STATE_HOME=home, XDG_CONFIG_HOME=home, WAYLAND_DEBUG="client")
        env.pop("DISPLAY", None)
        config = Path(home, "runic")
        config.mkdir()
        if not enabled:
            (config / "config.toml").write_text("version=1\n[appearance]\neffects=false\n", encoding="utf-8")
        events = json.loads(Path("scripts/motion.json").read_text(encoding="utf-8"))
        script = Path(home, "events.json")
        script.write_text(json.dumps([dict(e, t=2 + i * 2.6 + e["t"])
                                      for i in range(3) for e in events]), encoding="utf-8")
        args = [binary, "scripts/carriage.md", "--window-script", script]
        with subprocess.Popen(args, env=env, stdout=log, stderr=log) as app:
            try:
                time.sleep(2)
                start, cpu, gpu = sample(app.pid)
                time.sleep(8.5)
                end, cpu_end, gpu_end = sample(app.pid)
            finally:
                app.terminate()
                app.wait(timeout=5)
        log.seek(0)
        trace = log.read()
        if b"rune-script-done" not in trace:
            raise RuntimeError(trace[-500:])
        # Include gaps within animation bursts, omit pauses between interactions.
        surfaces = {}
        pattern = rb"\[(\d+):(\d+):([\d.]+)\].*?wl_surface[#@](\d+)\.attach\(wl_buffer"
        for h, m, s, surface in re.findall(pattern, trace):
            surfaces.setdefault(surface, []).append(1000 * (3600*int(h) + 60*int(m) + float(s)))
        if not surfaces:
            raise RuntimeError("Expected Wayland client trace with HH:MM:SS timestamps")
        times = max(surfaces.values(), key=len)
        intervals = [b-a for a,b in zip(times, times[1:]) if a-times[0] > 1800]
        print("All intervals including pauses, max ms", max(intervals, default=None),
              "gaps >=100ms", [round(g, 2) for g in intervals if g >= 100])
        gaps = sorted(b-a for a,b in zip(times, times[1:]) if 0 < b-a < 100 and a-times[0] > 1800)
        print(binary, enabled, "CPU core %", round(100*(cpu_end-cpu)/(end-start), 1),
              "gfx %", round(100*(gpu_end-gpu)/(end-start), 1) if gpu is not None and gpu_end is not None else "unavailable",
              "attach intervals", len(gaps))
        if gaps:
            print("median, p95 ms", statistics.median(gaps), gaps[int(.95*len(gaps))])


candidate = os.environ.get("RUNIC_BINARY", "target/debug/runic")
for binary in sys.argv[1:]:
    replay(binary, True)
replay(candidate, False)
replay(candidate, True)
