"""Exercise the workspace picker against disposable documents and private XDG state."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

out = Path("target/smoke")
out.mkdir(exist_ok=True, parents=True)
binary = Path(os.environ.get("RUNIC_BIN", "target/debug/runic"))


def key(t, name, **mods):
    return dict(t=t, type="key", name=name, **mods)


def typing(t, text):
    return dict(t=t, type="type", text=text, every=0.03)


files = [key(0.1, "p", cmd=True), typing(0.2, "nvg")]
content = [key(0.1, "f", cmd=True, shift=True), typing(0.2, "workspace"), key(1.1, "Down")]
with tempfile.TemporaryDirectory() as folder:
    temp = Path(folder)
    env = dict(os.environ, XDG_STATE_HOME=str(temp / "state"), XDG_CONFIG_HOME=str(temp / "config"))
    root = temp / "Notes"
    for name in ("Journal", "Notes", "Projects"):
        (root / name).mkdir(parents=True)
    note = root / "Notes/Navigation.md"
    original = """# Navigation

Use the **workspace** to collect project notes.

## Keyboard shortcuts

- Ctrl+P opens a file by name.
- Ctrl+Shift+F searches every note.
- Escape returns to the previous field.

Keep the workspace small enough to browse.
"""
    note.write_text(original, encoding="utf-8")
    (root / "Projects/Navigation.md").write_text("# Navigation\n\nPlan the next workspace review.", encoding="utf-8")
    (root / "Journal/Friday.md").write_text("# Field notes\n\nDiscuss workspace conventions with the team.", encoding="utf-8")
    script = temp / "events.json"
    if "--native" in sys.argv:
        # Open via fuzzy matching, jump to the second hit, replace only its
        # selected bytes and save this private fixture as an observable assertion.
        events = files + [key(1.2, "Enter")]
        events += [dict(e, t=e["t"] + 1.6) for e in content]
        events += [key(3, "Enter"), typing(3.4, "verified"), key(4, "s", cmd=True), key(4.6, "q", cmd=True)]
        script.write_text(json.dumps([dict(e, t=e["t"] + 1) for e in events]), encoding="utf-8")
        env.pop("DISPLAY", None)
        subprocess.run([binary, root, "--window-script", script], env=env, check=True, timeout=20)
        assert note.read_text(encoding="utf-8") == original.replace("**workspace**", "**verified**")
        print("Native finder, selection, edit and save verified")
    else:
        for mode, events, theme, size in [
            ("finder", files, "light", "900x520"),
            ("content", content, "dark", "900x520"),
            ("compact", content, "light", "580x510"),
            ("jump", content + [key(1.6, "Enter")], "dark", "900x520"),
        ]:
            tree = out / f"{mode}.json"
            script.write_text(json.dumps(events), encoding="utf-8")
            subprocess.run([binary, root, "--theme", theme, "--size", size, "--scale", "1",
                            "--script", script, "--at", "2", "--tree", tree,
                            "--snap", tree.with_suffix(".png")], env=env, check=True, timeout=30)
            elements = json.loads(tree.read_text(encoding="utf-8"))["elements"]
            keys = {e["key"]: e for e in elements if e.get("key")}
            if mode == "jump":
                start = original.index("workspace")
                assert keys["editor"]["focused"]
                assert keys["editor"]["selection"] == [start, start + len("workspace")]
            else:
                assert keys["workspace-query"]["focused"] and "editor" in keys and not keys["editor"]["focused"]
                assert "workspace-preview" in keys and "result-1" in keys
                assert any("**workspace**" in (e.get("text") or "") for e in elements)
            assert note.read_text(encoding="utf-8") == original
            assert not list(temp.rglob("*.draft"))
