"""Exercise the debug binary's actual Rune command line and element tree."""
import json
import os
from pathlib import Path
import subprocess

import tempfile

state = tempfile.TemporaryDirectory()
os.environ["XDG_STATE_HOME"] = state.name
out = Path("target/smoke")
out.mkdir(parents=True, exist_ok=True)
png = out / "editor.png"
tree = out / "tree.json"
for artifact in (png, tree):
    artifact.unlink(missing_ok=True)

subprocess.run([
    "cargo", "run", "--locked", "-p", "runic-app", "--",
    "--script", "scripts/edit.json", "--at", "1",
    "--tree", tree, "--snap", png,
], check=True)

elements = json.loads(tree.read_text(encoding="utf-8"))["elements"]
editor, = [e for e in elements if e.get("key") == "editor"]
expected = "Café\n**Rune**"
end = len(expected.encode())
if not (
    editor["role"] == "textbox" and editor["focused"] and editor["caret"]
    and editor["text"] == expected and editor["selection"] == [end, end]
):
    raise SystemExit(f"Unexpected editor after replay: {editor}")
if not png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
    raise SystemExit("Missing PNG signature")
print(f"Verified scripted input and caret in {tree}, rendered {png}")

# The same source must survive command-line loading, search and navigation.
source = Path("scripts/carriage.md")
subprocess.run([
    "cargo", "run", "--locked", "-p", "runic-app", "--", source,
    "--script", "scripts/find.json", "--at", "0.75",
    "--tree", out / "find.json", "--snap", out / "find.png",
], check=True)
elements = json.loads((out / "find.json").read_text())["elements"]
by_key = {e["key"]: e for e in elements if e.get("key")}
if not (
    by_key["editor"]["text"].encode() == source.read_bytes()
    and by_key["query"]["focused"] and by_key["query"]["text"] == "the"
    and any(e.get("text") == "2 / 12" for e in elements)
):
    raise SystemExit("Unexpected search result or source after replay")
