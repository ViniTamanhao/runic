"""Measure launch to the first Wayland surface commit with an attached buffer."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/runic").resolve()
with tempfile.TemporaryDirectory() as folder:
    env = dict(os.environ, WAYLAND_DEBUG="client", XDG_STATE_HOME=folder, XDG_CONFIG_HOME=folder)
    env.pop("DISPLAY", None)
    for _ in range(3):
        with tempfile.TemporaryFile() as log:
            start = time.monotonic()
            with subprocess.Popen([binary], env=env, cwd=folder, stderr=log) as child:
                try:
                    while time.monotonic() - start < 12:
                        trace = os.pread(log.fileno(), 2000000, 0)
                        attached = trace.find(b".attach(wl_buffer")
                        if attached >= 0 and b".commit()" in trace[attached:]:
                            break
                        if child.poll() is not None:
                            raise RuntimeError(trace[-500:])
                        time.sleep(0.002)
                    else:
                        raise TimeoutError(trace[-500:])
                    print("launch ms", round(1000 * (time.monotonic() - start), 2))
                    def cpu_seconds():
                        fields = Path(f"/proc/{child.pid}/stat").read_text().rsplit(")", 1)[1].split()
                        return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")

                    before = cpu_seconds()
                    idle_start = time.monotonic()
                    time.sleep(2)
                    print("idle CPU % of one core", round(
                        100 * (cpu_seconds() - before) / (time.monotonic() - idle_start), 2))
                    for line in Path(f"/proc/{child.pid}/smaps_rollup").read_text().splitlines():
                        if line.startswith(("Rss:", "Pss:")):
                            print(line)
                finally:
                    child.terminate()
                    child.wait(timeout=5)
