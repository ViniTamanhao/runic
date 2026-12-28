"""Rotate release test binaries to compare Runtime workloads or session tab switching."""
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

args = sys.argv[1:]
session_mode = "--session" in args
args = [a for a in args if a != "--session"]
binaries = [Path(arg).resolve(strict=True) for arg in args]
if len(binaries) < 2 or len(set(binaries)) != len(binaries):
    raise SystemExit("Pass [--session] and two or more distinct runic-app release test executables")

results = {binary: [] for binary in binaries}
units = {"s": 1000, "ms": 1, "µs": 0.001, "ns": 0.000001}
rounds = int(os.environ.get("RUNIC_ROUNDS", 5 if session_mode else 3))
if rounds < 1:
    raise SystemExit("Expected at least one round")
test_name = "tests::profile_session" if session_mode else "tests::profile_workloads"

for index in range(rounds):
    for binary in binaries[index % len(binaries):] + binaries[:index % len(binaries)]:
        with tempfile.TemporaryDirectory() as home:
            env = dict(os.environ, XDG_STATE_HOME=str(Path(home, "state")),
                       XDG_CONFIG_HOME=str(Path(home, "config")))
            env.pop("RUNIC_FRAMES", None)
            run = subprocess.run([
                binary, test_name, "--exact", "--ignored",
                "--nocapture", "--test-threads=1",
            ], check=True, env=env, encoding="utf-8", capture_output=True)
        print(binary.name, run.stderr, flush=True)
        if session_mode:
            first = re.search(r"first frame ([0-9.]+)(ms|µs|ns|s)", run.stderr)
            switch = re.search(r"switch mean ([0-9.]+)(ms|µs|ns|s)", run.stderr)
            watcher = re.search(r"idle watcher mean ([0-9.]+)(ms|µs|ns|s)", run.stderr)
            rss = re.findall(r"VmRSS:\s*(\d+)\s*kB", run.stderr)
            if not (first and switch and watcher and rss):
                raise SystemExit(f"Incomplete session timing data for {binary}")
            results[binary].append([
                float(first.group(1)) * units[first.group(2)],
                float(switch.group(1)) * units[switch.group(2)],
                float(watcher.group(1)) * units[watcher.group(2)] * 1000.0,
                float(rss[-1]),
            ])
        else:
            if re.findall(r"bytes (\d+) mount", run.stderr) != ["10870", "104352", "1050042"]:
                raise SystemExit(f"Unexpected fixture for {binary}")
            times = re.findall(r"(?:mount|edit|nav) ([0-9.]+)(ms|µs|ns|s)", run.stderr)
            if len(times) != 9:
                raise SystemExit(f"Incomplete timing data for {binary}")
            results[binary].append([float(n) * units[unit] for n, unit in times])

if session_mode:
    print("Medians: first_frame_ms switch_mean_ms idle_watcher_us rss_kib")
    for binary, samples in results.items():
        cols = [statistics.median(col) for col in zip(*samples)]
        print(f"{binary.name} {cols[0]:.3f} {cols[1]:.3f} {cols[2]:.3f} {int(cols[3])}")
else:
    print("Medians in ms, mount / insert / left for each size")
    for binary, samples in results.items():
        print(binary.name, *(f"{statistics.median(col):.3f}" for col in zip(*samples)))

for label, statistic in [("Minimum", min), ("Maximum", max)]:
    print(label, "in the same column order")
    for binary, samples in results.items():
        print(binary.name, *(f"{statistic(col):.3f}" for col in zip(*samples)))
