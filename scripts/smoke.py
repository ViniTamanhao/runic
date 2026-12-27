"""Exercise the debug binary's actual Rune command line and element tree."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

state = tempfile.TemporaryDirectory()
os.environ["XDG_STATE_HOME"] = state.name
os.environ["XDG_CONFIG_HOME"] = state.name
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

# Command-line loading, genuine Hybrid concealment, search and navigation.
source = Path("scripts/carriage.md")
subprocess.run([
    "cargo", "run", "--locked", "-p", "runic-app", "--", source,
    "--script", "scripts/find.json", "--at", "0.75",
    "--tree", out / "find.json", "--snap", out / "find.png",
], check=True)
elements = json.loads((out / "find.json").read_text(encoding="utf-8"))["elements"]
by_key = {e["key"]: e for e in elements if e.get("key")}
displayed = by_key["editor"]["text"]
concealed_markers = ("# ", "## ", "> ", "**café**", "*blue*", "`06:40`", "](map.md)", "```toml")
if not (
    all(m not in displayed for m in concealed_markers)
    and "The train to São Paulo" in displayed
    and "café" in displayed
    and "route" in displayed
    and 'arrival = "09:15"' in displayed
    and by_key["query"]["focused"] and by_key["query"]["text"] == "the"
    and any(e.get("text") == "2 / 12" for e in elements)
):
    raise SystemExit(f"Unexpected search result or concealed display after replay: {displayed!r}")
print("Verified concealed Hybrid display and search navigation in target/smoke/find.json")

# Verify standalone embedding example compiles and renders headlessly without runic-app.
embed_tree = out / "embed.json"
embed_png = out / "embed.png"
for artifact in (embed_tree, embed_png):
    artifact.unlink(missing_ok=True)
subprocess.run([
    "cargo", "run", "--locked", "-p", "runic-edit", "--example", "embed", "--",
    "--size", "800x620", "--scale", "1", "--settle",
    "--tree", embed_tree, "--snap", embed_png,
], check=True)
embed_els = json.loads(embed_tree.read_text(encoding="utf-8"))["elements"]
embed_editor, = [e for e in embed_els if e.get("key") == "editor"]
if "Embedded Runic Editor" not in embed_editor["text"] or not embed_png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
    raise SystemExit(f"Unexpected embed example output: {embed_editor}")
print(f"Verified standalone embed example in {embed_tree}, rendered {embed_png}")

# Use fresh config for each slot. Confirm the custom file changes layout too.
for slot in ("light", "dark", "custom"):
    with tempfile.TemporaryDirectory() as home:
        if slot == "custom":
            config = Path(home, "runic")
            config.mkdir()
            (config / "light.toml").write_bytes(Path("examples/light.toml").read_bytes())
        tree = out / f"{slot}.json"
        png = tree.with_suffix(".png")
        subprocess.run([
            "target/debug/runic", source, "--size", "860x780", "--scale", "1",
            "--theme", "dark" if slot == "dark" else "light", "--settle",
            "--tree", tree, "--snap", png,
        ], check=True, env=dict(os.environ, XDG_CONFIG_HOME=home, XDG_STATE_HOME=home))
        field, = [e for e in json.loads(tree.read_text())["elements"] if e.get("key") == "editor"]
        assert field["focused"] and field["rect"][2] == (660 if slot == "custom" else 756), field
        assert png.read_bytes().startswith(b"\x89PNG")
