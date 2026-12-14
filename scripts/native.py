"""Opt-in native replay. Use only a fresh private document."""
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory() as folder:
    os.environ["XDG_STATE_HOME"] = folder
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

# Kill our own dirty process after the idle write. Inspect startup separately
# with headless Rune, then recover and explicitly save in a second window.
with tempfile.TemporaryDirectory() as folder:
    os.environ["XDG_STATE_HOME"] = folder
    path = Path(folder) / "sample.md"
    path.write_bytes(b"base")
    drafts = Path(folder) / "runic/recovery"
    with subprocess.Popen(["target/debug/runic", path, "--window-script", "scripts/edit.json"],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        try:
            output, _ = app.communicate(timeout=6)
        except subprocess.TimeoutExpired:
            app.kill()
            output, _ = app.communicate(timeout=5)
    if app.returncode != -9 or not list(drafts.glob("*.draft")) or path.read_bytes() != b"base":
        raise SystemExit(f"Missing checkpoint or original changed {app.returncode} {list(drafts.glob("*"))} {path.read_bytes()!r}: {output[-500:]!r}")
    for theme in ("light", "dark"):
        out = Path("target/smoke")
        out.mkdir(parents=True, exist_ok=True)
        tree = out / f"recovery-{theme}.json"
        subprocess.run(["target/debug/runic", "--theme", theme, "--scale", "1", "--settle",
                        "--tree", tree, "--snap", tree.with_suffix(".png")], check=True, timeout=15)
        if '"recover"' not in tree.read_text():
            raise SystemExit("Expected startup recovery action")
    with subprocess.Popen(["target/debug/runic", "--window-script", "scripts/recover.json"],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        try:
            output, _ = app.communicate(timeout=10)
        except subprocess.TimeoutExpired:
            app.kill()
            output, _ = app.communicate(timeout=5)
            raise SystemExit(f"Timed out after recovery {path.read_bytes()!r} {output[-500:]!r}")
    if path.read_bytes() != "Café\n**Rune**".encode() or list(drafts.glob("*.draft")):
        raise SystemExit(f"Recovery replay failed: {output[-500:]!r}")
    print("Recovered a killed session, saved explicitly and removed the draft")
