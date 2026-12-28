"""Opt-in native replay. Use only a fresh private document."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

def replay(folder, name):
    # Give the compositor time to map and focus the real window. Keep the
    # same events and assertions as the fast headless replay.
    events = json.loads(Path(f"scripts/{name}.json").read_text(encoding="utf-8"))
    for event in events:
        event["t"] += 1.0
    script = Path(folder) / f"{name}.json"
    script.write_text(json.dumps(events), encoding="utf-8")
    return script


with tempfile.TemporaryDirectory() as folder:
    os.environ["XDG_STATE_HOME"] = folder
    os.environ["XDG_CONFIG_HOME"] = str(Path(folder) / "config")
    config = Path(os.environ["XDG_CONFIG_HOME"], "runic")
    config.mkdir(parents=True)
    (config / "light.toml").write_bytes(Path("examples/light.toml").read_bytes())
    path = Path(folder) / "sample.md"
    path.write_bytes(b"old\r\n")
    with subprocess.Popen([
        "target/debug/runic", path, "--window-script", replay(folder, "save")
    ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        try:
            output, _ = app.communicate(timeout=6)
        except subprocess.TimeoutExpired:
            app.terminate()
            output, _ = app.communicate(timeout=5)
    if b"rune-script-done" not in output or path.read_bytes() != "# Café".encode():
        raise SystemExit(f"Native save replay failed {path.read_bytes()!r} {output[-500:]!r}")
    assert 'theme = "light"' in (config / "config.toml").read_text(encoding="utf-8")
    assert (config / "light.toml").read_bytes() == Path("examples/light.toml").read_bytes()
    print("Native theme switch persisted and save preserved expected UTF-8 bytes")

# Kill our own dirty process after the idle write. Inspect startup separately
# with headless Rune, then recover and explicitly save in a second window.
with tempfile.TemporaryDirectory() as folder:
    os.environ["XDG_STATE_HOME"] = folder
    os.environ["XDG_CONFIG_HOME"] = str(Path(folder) / "config")
    path = Path(folder) / "sample.md"
    path.write_bytes(b"base")
    drafts = Path(folder) / "runic/recovery"
    with subprocess.Popen(["target/debug/runic", path, "--window-script", replay(folder, "edit")],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        # Wait for the final committed draft instead of assuming a frame rate.
        deadline = time.monotonic() + 10
        while app.poll() is None and time.monotonic() < deadline:
            if any(b"**Rune**" in draft.read_bytes() for draft in drafts.glob("*.draft")):
                break
            time.sleep(0.05)
        if app.poll() is None:
            app.kill()
        output, _ = app.communicate(timeout=5)
    if app.returncode != -9 or not list(drafts.glob("*.draft")) or path.read_bytes() != b"base":
        raise SystemExit(f"Missing checkpoint or original changed {app.returncode} {list(drafts.iterdir())} {path.read_bytes()!r}: {output[-500:]!r}")
    for theme in ("light", "dark"):
        out = Path("target/smoke")
        out.mkdir(parents=True, exist_ok=True)
        tree = out / f"recovery-{theme}.json"
        subprocess.run(["target/debug/runic", "--theme", theme, "--scale", "1", "--settle",
                        "--tree", tree, "--snap", tree.with_suffix(".png")], check=True, timeout=15)
        elements = json.loads(tree.read_text(encoding="utf-8"))["elements"]
        keys = {e.get("key") for e in elements if e.get("role") == "button"}
        if not {"recover", "later", "forget"} <= keys:
            raise SystemExit("Expected startup recovery actions")
    with subprocess.Popen(["target/debug/runic", "--window-script", replay(folder, "recover")],
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as app:
        try:
            output, _ = app.communicate(timeout=10)
        except subprocess.TimeoutExpired:
            app.kill()
            output, _ = app.communicate(timeout=5)
            raise SystemExit(f"Timed out after recovery {path.read_bytes()!r} {output[-500:]!r}")
    if path.read_bytes() != "Café\n**Rune**".encode() or list(drafts.glob("*.draft")):
        raise SystemExit(f"Recovery replay failed {path.read_bytes()!r} {list(drafts.iterdir())}: {output[-500:]!r}")
    print("Recovered a killed session, saved explicitly and removed the draft")

# Make only this child's portal connection fail. Each dismiss/cancel/discard
# target must exist when scripted. An early clean quit would skip the prompts.
with tempfile.TemporaryDirectory() as folder:
    env = dict(os.environ, XDG_STATE_HOME=folder, XDG_CONFIG_HOME=folder,
               DBUS_SESSION_BUS_ADDRESS=f"unix:path={folder}/missing")
    try:
        result = subprocess.run(
            ["target/debug/runic", "--window-script", replay(folder, "portal-failure")],
            env=env, capture_output=True, timeout=24, check=True)
    except subprocess.TimeoutExpired as exc:
        raise SystemExit(f"Portal replay timed out: {exc.stdout!r} {exc.stderr!r}") from exc
    log = result.stdout + result.stderr
    if b"rune-script-done" not in log or list(Path(folder).rglob("*.draft")):
        raise SystemExit(f"Expected two portal errors and a confirmed discard: {log[-500:]!r}")
    print("Handled unavailable portal, cancelled dirty quit, then discarded")

# Terminate with both a named and an inactive draft. Restore in a new
# process, checking both dirty indicators before any explicit save.
with tempfile.TemporaryDirectory() as folder:
    base = Path(folder)
    env = dict(os.environ, XDG_STATE_HOME=folder, XDG_CONFIG_HOME=str(base / "config"))
    original = base / "original.md"
    original.write_bytes(b"baseline\r\n")
    events = base / "two.json"
    events.write_text(json.dumps([
        dict(t=1, type="type", text="first", every=.04),
        dict(t=1.5, type="key", name="t", cmd=True),
        dict(t=2, type="type", text="second", every=.04),
    ]), encoding="utf-8")
    drafts = base / "runic/recovery"
    with subprocess.Popen(["target/debug/runic", original, "--window-script", events],
                          env=env) as child:
        try:
            deadline = time.monotonic() + 12
            while len(list(drafts.glob("*.draft"))) != 2:
                assert child.poll() is None and time.monotonic() < deadline
                time.sleep(.1)
        finally:
            child.kill()
            child.wait(timeout=5)
    assert child.returncode == -9
    events.write_text(json.dumps([dict(t=.3, type="click", key="recover-all")]), encoding="utf-8")
    tree = base / "tree.json"
    subprocess.run(["target/debug/runic", "--script", events, "--at", "1.5", "--tree", tree],
                   env=env, check=True, timeout=20)
    elements = json.loads(tree.read_text(encoding="utf-8"))["elements"]
    tabs = [e for e in elements if e["role"] == "tab"]
    assert len(tabs) == 2 and all(t.get("description") == "Unsaved edits" for t in tabs), tabs
    assert original.read_bytes() == b"baseline\r\n"
    print("Recovered both dirty tabs after SIGKILL without saving the original")
