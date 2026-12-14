"""Opt-in native replay. Use only a fresh private document."""
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    path = Path(folder) / "sample.md"
    path.write_bytes(b"old\r\n")
    with subprocess.Popen([
        "target/debug/runic", path, "--window-script", "scripts/save.json"
    ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        try:
            output, _ = app.communicate(timeout=6)
        except subprocess.TimeoutExpired:
            app.terminate()
            output, _ = app.communicate(timeout=5)
    if b"rune-script-done" not in output or path.read_bytes() != "# Café".encode():
        raise SystemExit(f"Native save replay failed. {output[-500:]!r}")
    print("Native script completed and saved the expected UTF-8 bytes")
