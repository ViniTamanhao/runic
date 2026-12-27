"""Rotate release test binaries to compare the original Runtime workload."""
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

binaries = [Path(arg).resolve(strict=True) for arg in sys.argv[1:]]
if len(binaries) < 2 or len(set(binaries)) != len(binaries):
    raise SystemExit("Pass two or more distinct runic-app release test executables")
results = {binary: [] for binary in binaries}
units = {"s": 1000, "ms": 1, "µs": 0.001, "ns": 0.000001}
for index in range(3):
    for binary in binaries[index:] + binaries[:index]:
        with tempfile.TemporaryDirectory() as home:
            env = dict(os.environ, XDG_STATE_HOME=str(Path(home, "state")),
                       XDG_CONFIG_HOME=str(Path(home, "config")))
            env.pop("RUNIC_FRAMES", None)
            run = subprocess.run([
                binary, "tests::profile_workloads", "--exact", "--ignored",
                "--nocapture", "--test-threads=1",
            ], check=True, env=env, text=True, capture_output=True)
        print(binary.name, run.stderr, flush=True)
        if re.findall(r"bytes (\d+) mount", run.stderr) != ["10870", "104352", "1050042"]:
            raise SystemExit(f"Unexpected fixture for {binary}")
        times = re.findall(r"(?:mount|edit|nav) ([0-9.]+)(ms|µs|ns|s)", run.stderr)
        if len(times) != 9:
            raise SystemExit(f"Incomplete timing data for {binary}")
        results[binary].append([float(n) * units[unit] for n, unit in times])

print("Medians in ms, mount / insert / left for each size")
for binary, samples in results.items():
    print(binary.name, *(f"{statistics.median(col):.3f}" for col in zip(*samples)))
