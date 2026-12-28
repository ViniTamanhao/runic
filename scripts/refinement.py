"""Compare search presence and tab geometry with an isolated workspace."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

out = Path("target/smoke")
out.mkdir(parents=True, exist_ok=True)
binary = os.environ.get("RUNIC_BIN", "target/debug/runic")
for slot, size, scale in [("light", "920x620", "1"), ("dark", "580x420", "2"),
                           ("custom", "860x640", "1.5")]:
    with tempfile.TemporaryDirectory() as home:
        root = Path(home, "Notebook")
        root.mkdir()
        if slot == "custom":
            config = Path(home, "runic")
            config.mkdir()
            (config / "light.toml").write_bytes(Path("examples/light.toml").read_bytes())
        note = root / "Long title with a café, a mountain and a morning train.md"
        note.write_text("# Trip\n\n- first\n  + [X] café\n  * [ ] later\n", encoding="utf-8")
        script = Path(home, "events.json")
        script.write_text(json.dumps([
            dict(t=.1, type="click", key="tree-row-0"),
            dict(t=.2, type="type", text="a"),
            dict(t=.6, type="key", name="p", cmd=True),
            dict(t=1.2, type="key", name="Escape"),
            dict(t=1.6, type="key", name="f", cmd=True),
        ]), encoding="utf-8")
        for label, at in [("tabs", .5), ("enter", .65), ("exit", 1.25), ("find", 1.65)]:
            tree = out / f"refine-{slot}-{label}.json"
            subprocess.run([binary, root, "--theme", "dark" if slot == "dark" else "light",
                            "--size", size, "--scale", scale, "--script", script,
                            "--at", str(at), "--snap", tree.with_suffix(".png"), "--tree", tree],
                           check=True, env=dict(os.environ, XDG_CONFIG_HOME=home, XDG_STATE_HOME=str(Path(home, label))))
            data = json.loads(tree.read_text(encoding="utf-8"))
            keyed = {e["key"]: e for e in data["elements"] if e.get("key")}
            if "RUNIC_BASELINE" in os.environ:
                continue
            assert "editor" in keyed
            assert "• first" in keyed["editor"]["text"]
            assert "☑ café" in keyed["editor"]["text"] and "☐ later" in keyed["editor"]["text"]
            assert keyed[{"enter": "workspace-query", "find": "query"}.get(label, "editor")]["focused"]
            if label in ("enter", "find") and not data["reduced_motion"]:
                panel = keyed["navigator" if label == "enter" else "find-bar"]
                assert 0 < panel["opacity"] < 1, panel
            assert note.read_text(encoding="utf-8").startswith("# Trip")
