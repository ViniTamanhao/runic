"""Package the locked native Linux build with deterministic archive metadata."""
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib

host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
if host != "x86_64-unknown-linux-gnu":
    raise SystemExit(f"Unvalidated packaging target {host}")
version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
name = f"runic-{version}-linux-x86_64"
out = Path("target/dist")
out.mkdir(parents=True, exist_ok=True)
archive = out / f"{name}.tar.gz"

files = {"runic": Path("target/release/runic"), "example.md": Path("scripts/carriage.md"),
         "licenses/Rune": Path("references/rune/LICENSE"), "Cargo.lock": Path("Cargo.lock")}
for path in Path("references/rune/crates/rune/assets").glob("*-LICENSE.txt"):
    files[f"licenses/{path.name}"] = path
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", host,
]))
for package in metadata["packages"]:
    root = Path(package["manifest_path"]).parent
    for path in root.iterdir():
        if path.is_file() and path.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")):
            files[f"licenses/{package['name']}-{package['version']}/{path.name}"] = path

with gzip.GzipFile(archive, "wb", mtime=0) as compressed, tarfile.open(
    fileobj=compressed, mode="w", format=tarfile.GNU_FORMAT
) as tar:
    for member, path in sorted(files.items()):
        info = tarfile.TarInfo(f"{name}/{member}")
        info.mode = 0o755 if member == "runic" else 0o644
        info.size = path.stat().st_size
        with path.open("rb") as source:
            tar.addfile(info, source)
with archive.open("rb") as source:
    digest = hashlib.file_digest(source, "sha256").hexdigest()
checksum = f"{digest}  {archive.name}\n"
(out / f"{archive.name}.sha256").write_text(checksum)
print(checksum, end="")
