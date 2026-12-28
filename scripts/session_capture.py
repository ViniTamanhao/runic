"""Capture the same file before interruption and after accepting a conflicting draft."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

out = Path("target/smoke")
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as folder:
    base = Path(folder)
    root = base / "Notebook"
    root.mkdir()
    env = dict(os.environ, XDG_STATE_HOME=str(base / "state"), XDG_CONFIG_HOME=str(base / "config"))
    note = root / "Journal.md"
    note.write_text("Field notes\n\nThe **morning train** arrives at seven.\n", encoding="utf-8")
    script = base / "events.json"

    def capture(name, args, events):
        tree = out / f"{name}.json"
        script.write_text(json.dumps(events), encoding="utf-8")
        subprocess.run(["target/debug/runic", *args, "--theme", "light", "--size", "900x510",
                        "--scale", "1", "--script", script, "--at", "2.5",
                        "--tree", tree, "--snap", tree.with_suffix(".png")],
                       env=env, check=True, timeout=30)
        return {e["key"]: e for e in json.loads(tree.read_text(encoding="utf-8"))["elements"] if e.get("key")}

    before = capture("session-before", [note], [
        dict(t=0.2, type="type", text="# Journal · ", every=0.03)])
    assert "external-bar" not in before
    note.write_text("Edited elsewhere", encoding="utf-8")
    after = capture("session-conflict", [], [dict(t=0.2, type="click", key="recover"),
                                            dict(t=0.6, type="click", key="dismiss")])
    assert "external-bar" in after and "reload" not in after
    assert after["editor"]["text"] == before["editor"]["text"]
    assert note.read_text(encoding="utf-8") == "Edited elsewhere"
