"""Collect repeated, optimized CPU workloads with fresh application state."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

build = subprocess.check_output([
    "cargo", "test", "--release", "--workspace", "--locked", "--no-run",
    "--message-format=json",
], encoding="utf-8")
binaries = {}
for line in build.splitlines():
    item = json.loads(line)
    if item.get("executable") and item["profile"]["test"]:
        binaries[item["target"]["name"]] = item["executable"]

for sample in range(1, 4):
    print(f"Sample {sample}", flush=True)
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, XDG_CONFIG_HOME=str(Path(home, "config")),
                   XDG_STATE_HOME=str(Path(home, "state")))
        env.pop("RUNIC_FRAMES", None)
        for name, query in [("runic", "profile_"), ("runic_edit", "profile_")]:
            subprocess.run([binaries[name], query, "--ignored", "--nocapture",
                            "--test-threads=1"], check=True, env=env)
        for size in ("100", "5000"):
            subprocess.run([binaries["runic"], "measure_workspace_queries", "--ignored",
                            "--nocapture"], check=True, env=dict(env, RUNIC_FILES=size))
