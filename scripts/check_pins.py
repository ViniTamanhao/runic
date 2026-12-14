"""Tie Rune's own Cargo checks to the submodule recorded in the index."""
from pathlib import Path
import subprocess
import sys
import tomllib

root = Path("references/rune")
with open("Cargo.toml", "rb") as manifest:
    rune = tomllib.load(manifest)["workspace"]["dependencies"]["rune"]

if rune["git"] != "https://github.com/anomalyco/rune":
    sys.exit("Expected Rune's upstream URL")
if not (root / ".git").exists():
    sys.exit("Run git submodule update --init references/rune")
for args in (["rev-parse", ":references/rune"], ["-C", root, "rev-parse", "HEAD"]):
    if subprocess.check_output(["git", *args], text=True).strip() != rune["rev"]:
        sys.exit("Rune's gitlink, checkout and full Cargo revision must agree")
subprocess.run([
    sys.executable, root / "scripts/check_rune_pins.py",
    "--rune-manifest", root / "Cargo.toml",
], check=True)

external = Path("examples/external")
with (external / "Cargo.toml").open("rb") as manifest:
    consumer = tomllib.load(manifest)["dependencies"]["rune"]
if (consumer["git"], consumer["rev"]) != (rune["git"], rune["rev"]):
    sys.exit("External consumer must pin the same Rune source")
subprocess.run([
    sys.executable, root / "scripts/check_rune_pins.py",
    "--rune-manifest", root / "Cargo.toml",
    "--manifest", external / "Cargo.toml", "--lock", external / "Cargo.lock",
], check=True)
