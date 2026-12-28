"""Measure Wayland launch-to-commit and untraced idle CPU / memory."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/runic").resolve()
with tempfile.TemporaryDirectory() as folder:
    base_env = dict(os.environ, XDG_STATE_HOME=folder, XDG_CONFIG_HOME=folder)
    base_env.pop("DISPLAY", None)
    base_env.pop("WAYLAND_DEBUG", None)
    trace_env = dict(base_env, WAYLAND_DEBUG="client")
    args = [binary]
    if len(sys.argv) > 2:
        # Mirror runic-edit/src/workload.rs. Never open a user-supplied document.
        size = int(sys.argv[2])
        if size not in (10240, 102400, 1048576):
            raise SystemExit("Expected 10240, 102400 or 1048576 bytes")
        block = ("> - **hit *東京*** [hit](url) `café`\n\n" * 12 + "hit é " * 240 + "\n\n").encode()
        note = Path(folder, "profile.md")
        note.write_bytes(block * ((size + len(block) - 1) // len(block)))
        print("bytes", note.stat().st_size)
        args.append(note)

    def cpu_seconds(pid):
        fields = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8").rsplit(")", 1)[1].split()
        return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")

    for _ in range(3):
        # Measure launch to first surface commit with an attached buffer (requires WAYLAND_DEBUG).
        with tempfile.TemporaryFile() as log:
            start = time.monotonic()
            with subprocess.Popen(args, env=trace_env, cwd=folder, stderr=log) as child:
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
                    launch_s = time.monotonic() - start
                    print("launch ms", round(1000 * launch_s, 2))
                finally:
                    child.terminate()
                    child.wait(timeout=5)

        # Measure idle CPU and RSS/PSS without WAYLAND_DEBUG tracing overhead.
        with subprocess.Popen(
            args, env=base_env, cwd=folder, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        ) as child:
            try:
                time.sleep(max(0.5, launch_s + 0.5))
                for phase in ("initial", "settled"):
                    before = cpu_seconds(child.pid)
                    idle_start = time.monotonic()
                    time.sleep(2)
                    print(phase, "idle CPU % of one core", round(
                        100 * (cpu_seconds(child.pid) - before) / (time.monotonic() - idle_start), 2))
                    if phase == "initial":
                        time.sleep(1)
                for line in Path(f"/proc/{child.pid}/smaps_rollup").read_text(encoding="utf-8").splitlines():
                    if line.startswith(("Rss:", "Pss:")):
                        print(line)
            finally:
                child.terminate()
                child.wait(timeout=5)
