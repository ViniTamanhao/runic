"""Wayland restart and inotify replay against a disposable workspace."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


def command(t, name):
    return dict(t=t, type="key", name=name, cmd=True)


with tempfile.TemporaryDirectory() as folder:
    base = Path(folder)
    root = base / "Notes"
    root.mkdir()
    env = dict(os.environ, XDG_STATE_HOME=str(base / "state"), XDG_CONFIG_HOME=str(base / "config"))
    env.pop("DISPLAY", None)
    note = root / "Welcome.md"
    note.write_text("old", encoding="utf-8")
    script = base / "events.json"
    script.write_text(json.dumps([command(1.1, "p"), dict(t=2.2, type="key", name="Enter"),
                                  command(3, "q")]), encoding="utf-8")
    binary = "target/debug/runic"
    subprocess.run([binary, root, "--window-script", script], env=env, check=True, timeout=12)
    state, = (base / "state/runic/sessions").glob("*/session.json")
    assert bytes(json.loads(state.read_text(encoding="utf-8"))["tabs"][0]["path"]) == bytes(note)
    script.write_text(json.dumps([dict(t=4, type="click", key="reload"),
                                  command(4.5, "a"), dict(t=5, type="type", text="verified", every=0.03),
                                  command(6, "s"), command(7, "q")]), encoding="utf-8")
    with subprocess.Popen([binary, "--window-script", script], env=env) as app:
        try:
            time.sleep(2)
            note.write_text("external", encoding="utf-8")
            assert app.wait(timeout=12) == 0
        finally:
            if app.poll() is None:
                app.kill()
    assert note.read_text(encoding="utf-8") == "verified"
    print("Clean restart, external edit, explicit reload and save verified")
