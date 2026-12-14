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
files["README.md"] = Path("README.md")
files["LICENSE"] = Path("LICENSE")
files["CHANGELOG.md"] = Path("CHANGELOG.md")
for path in [*Path("docs").glob("*.md"), *Path("docs/images").glob("*.png")]:
    if path.name != "pull-request.md":
        files[path.as_posix()] = path
files["licenses/Rune-NOTICES.md"] = Path("references/rune/THIRD_PARTY_NOTICES.md")
for font in ("Inter", "IBMPlexMono"):
    path = Path(f"references/rune/crates/rune/assets/{font}-LICENSE.txt")
    files[f"licenses/{path.name}"] = path
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", host,
]))
inventory = []
for package in sorted(metadata["packages"], key=lambda p: p["id"]):
    if package["id"] in metadata["workspace_members"]:
        continue
    root = Path(package["manifest_path"]).parent
    key = f"{package['name']}-{package['version']}"
    notices = set()
    for path in root.iterdir():
        if path.is_file() and path.name.upper().startswith(
            ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")
        ):
            notices.add(path)
    if package["license_file"]:
        notices.add(root / package["license_file"])
    for path in Path("docs/notices", key).glob("*"):
        notices.add(path)
    members = []
    for path in sorted(notices):
        member = f"licenses/{key}/{path.name}"
        if member in files and files[member] != path:
            raise SystemExit(f"Notice collision for {member}")
        files[member] = path
        members.append(member)
    if not members and (package["source"] or "").startswith("git+https://github.com/anomalyco/rune?"):
        members.append("licenses/Rune")
    if not members or not (package["license"] or package["license_file"]):
        raise SystemExit(f"Review dependency notices for {key}")
    inventory.append({"name": package["name"], "version": package["version"],
                      "source": package["source"], "license": package["license"],
                      "notices": sorted(members)})
index = out / "dependencies.json"
index.write_text(json.dumps(inventory, indent=2) + "\n")
files["licenses/dependencies.json"] = index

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
