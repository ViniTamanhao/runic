"""Capture wrapped lists, long titles and focus across theme and scale changes."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

binary = os.environ.get("RUNIC_BIN", "target/debug/runic")
out = Path(os.environ.get("RUNIC_CAPTURES", "target/smoke/matrix"))
out.mkdir(parents=True, exist_ok=True)
source = """Field notes

# A morning walk

- Follow the **riverside** path to the footbridge, then cross the water and continue past the old station towards the café.
  + [X] Pick up a copy of the timetable for 東京 and check the platform before departure.
  + [ ] Remember the map, the spare batteries and the notebook with the blue cover.

12. Leave a note for the next visitor, including directions to the nearest station and the last train home.

> The river was quiet.
"""
for slot in ("light", "dark", "custom"):
    with tempfile.TemporaryDirectory() as home:
        note = Path(home, "Morning walk along the river and through the old town.md")
        note.write_bytes(source.replace("\n", "\r\n").encode())
        if slot == "custom":
            config = Path(home, "runic")
            config.mkdir()
            (config / "light.toml").write_bytes(Path("examples/light.toml").read_bytes())
        for width in (580, 700, 1280):
            for scale in (1, 1.5, 2):
                stem = f"{slot}-{width}-{scale}"
                tree = out / (stem + ".json")
                png = out / (stem + ".png")
                env = dict(os.environ, XDG_CONFIG_HOME=home, XDG_STATE_HOME=str(Path(home, stem)))
                subprocess.run([binary, note, "--theme", "dark" if slot == "dark" else "light",
                                "--size", f"{width}x650", "--scale", str(scale), "--settle",
                                "--tree", tree, "--snap", png], check=True, env=env)
                data = json.loads(tree.read_text(encoding="utf-8"))
                fields = {e["key"]: e for e in data["elements"] if e.get("key")}
                assert data["scale"] == scale and data["viewport"] == [width, 650]
                assert fields["editor"]["focused"] and not data["animating"]
                assert all(s in fields["editor"]["text"] for s in ("• Follow", "☑ Pick", "☐ Remember"))
                for key in ("tab-strip", "source", "hybrid", "find", "theme"):
                    x, _, w, _ = fields[key]["rect"]
                    assert 0 <= x < x + w <= width, (stem, key, x, w)
                assert png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
                assert note.read_bytes() == source.replace("\n", "\r\n").encode()
