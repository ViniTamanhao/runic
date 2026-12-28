"""Check the independent lock, render both modes and navigate two Find fields."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib

root = Path("examples/external")
packages = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))["package"]
names = [p["name"] for p in packages]
if names.count("rune") != 1 or {"runic-app", "rfd"} & set(names):
    raise SystemExit("Expected one Rune and no app or dialog dependency")
out = Path("target/smoke")
out.mkdir(parents=True, exist_ok=True)


def render(name, *args):
    tree = out / f"{name}.json"
    png = tree.with_suffix(".png")
    tree.unlink(missing_ok=True)
    png.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as state:
        subprocess.run([
            "cargo", "run", "--locked", "--manifest-path", root / "Cargo.toml", "--",
            "--size", "940x480", "--scale", "1", "--snap", png, "--tree", tree, *args,
        ], check=True, env=dict(os.environ, XDG_STATE_HOME=state))
    assert png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
    elements = json.loads(tree.read_text(encoding="utf-8"))["elements"]
    return {e["key"]: e for e in elements if e.get("key")}, [e.get("text") for e in elements]


fields, _ = render("external", "--settle")
assert fields["Draft-editor"]["focused"]
assert "**morning train**" not in fields["Draft-editor"]["text"]
assert "café" in fields["Draft-editor"]["text"] and "☐ Camera" in fields["Draft-editor"]["text"]
assert "**own history**" in fields["Notes-editor"]["text"]
fields, labels = render("external-find", "--script", "scripts/external.json", "--at", "1.4")
assert fields["Draft-query"]["focused"] and fields["Draft-query"]["text"] == "train"
assert not fields["Notes-query"]["focused"] and fields["Notes-query"]["text"] == "Ctrl"
assert "2 / 2" in labels and "2 / 4" in labels
assert "**own history**" not in fields["Notes-editor"]["text"]
assert "• Ctrl+E switches modes" in fields["Notes-editor"]["text"]
print("Verified distinct editor keys, modes, focus and concurrent Find results")
