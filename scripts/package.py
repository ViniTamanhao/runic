"""Package the locked native desktop build with deterministic archive metadata."""
import gzip
import hashlib
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

TARGETS = {
    "x86_64-unknown-linux-gnu": ("linux-x86_64", False),
    "aarch64-apple-darwin": ("macos-aarch64", True),
    "x86_64-apple-darwin": ("macos-x86_64", True),
}

host = subprocess.check_output(["rustc", "-vV"], encoding="utf-8").split("host: ")[1].splitlines()[0]
if host not in TARGETS:
    raise SystemExit(f"Unvalidated packaging target {host}")
platform_slug, is_macos = TARGETS[host]

version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
name = f"runic-{version}-{platform_slug}"
out = Path("target/dist")
out.mkdir(parents=True, exist_ok=True)
archive = out / f"{name}.tar.gz"

resources = {
    "example.md": Path("scripts/carriage.md"),
    "examples/light.toml": Path("examples/light.toml"),
    "licenses/Rune": Path("references/rune/LICENSE"),
    "Cargo.lock": Path("Cargo.lock"),
    "README.md": Path("README.md"),
    "LICENSE": Path("LICENSE"),
    "CHANGELOG.md": Path("CHANGELOG.md"),
    "docs/performance-034.csv": Path("docs/performance-034.csv"),
    "licenses/Rune-NOTICES.md": Path("references/rune/THIRD_PARTY_NOTICES.md"),
}
for path in [*Path("docs").glob("*.md"), *Path("docs/images").glob("*.png")]:
    if path.name != "pull-request.md":
        resources[path.as_posix()] = path
for font in ("Inter", "IBMPlexMono"):
    path = Path(f"references/rune/crates/rune/assets/{font}-LICENSE.txt")
    resources[f"licenses/{path.name}"] = path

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
        if member in resources and resources[member] != path:
            raise SystemExit(f"Notice collision for {member}")
        resources[member] = path
        members.append(member)
    if not members and (package["source"] or "").startswith("git+https://github.com/anomalyco/rune?"):
        members.append("licenses/Rune")
    if not members or not (package["license"] or package["license_file"]):
        raise SystemExit(f"Review dependency notices for {key}")
    inventory.append({
        "name": package["name"],
        "version": package["version"],
        "source": package["source"],
        "license": package["license"],
        "notices": sorted(members),
    })

index = out / "dependencies.json"
index.write_text(json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
resources["licenses/dependencies.json"] = index

binary = Path("target/release/runic")
if not binary.is_file():
    raise SystemExit(f"Missing release binary at {binary}")


def write_tar(entries):
    with gzip.GzipFile(archive, "wb", mtime=0) as compressed, tarfile.open(
        fileobj=compressed, mode="w", format=tarfile.GNU_FORMAT
    ) as tar:
        for member, path, mode in sorted(entries, key=lambda item: item[0]):
            info = tarfile.TarInfo(f"{name}/{member}")
            info.mode = mode
            info.size = path.stat().st_size
            with path.open("rb") as source:
                tar.addfile(info, source)


if is_macos:
    with tempfile.TemporaryDirectory() as stage:
        bundle = Path(stage, "Runic.app")
        macos_dir = bundle / "Contents/MacOS"
        res_dir = bundle / "Contents/Resources"
        macos_dir.mkdir(parents=True)
        res_dir.mkdir(parents=True)

        bundled_bin = macos_dir / "runic"
        shutil.copy2(binary, bundled_bin)
        bundled_bin.chmod(0o755)

        for rel, src in resources.items():
            dst = res_dir / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

        plist_data = {
            "CFBundleDevelopmentRegion": "en",
            "CFBundleDisplayName": "Runic.md",
            "CFBundleExecutable": "runic",
            "CFBundleIdentifier": "md.runic.Runic",
            "CFBundleInfoDictionaryVersion": "6.0",
            "CFBundleName": "Runic",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version,
            "CFBundleVersion": version,
            "LSApplicationCategoryType": "public.app-category.productivity",
            "LSMinimumSystemVersion": "13.0",
            "NSHighResolutionCapable": True,
            "NSSupportsAutomaticGraphicsSwitching": True,
            "CFBundleDocumentTypes": [
                {
                    "CFBundleTypeName": "Markdown Document",
                    "CFBundleTypeRole": "Editor",
                    "LSHandlerRank": "Alternate",
                    "CFBundleTypeExtensions": ["md", "markdown", "mdown"],
                    "LSItemContentTypes": ["net.daringfireball.markdown"],
                }
            ],
        }
        (bundle / "Contents/Info.plist").write_bytes(plistlib.dumps(plist_data))

        subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(bundle)], check=True)

        entries = []
        for path in sorted(bundle.rglob("*")):
            if path.is_file():
                rel = path.relative_to(stage).as_posix()
                mode = 0o755 if path == bundled_bin else 0o644
                entries.append((rel, path, mode))
        write_tar(entries)
else:
    entries = [("runic", binary, 0o755)]
    for rel, src in resources.items():
        entries.append((rel, src, 0o644))
    write_tar(entries)

with archive.open("rb") as source:
    digest = hashlib.file_digest(source, "sha256").hexdigest()
checksum = f"{digest}  {archive.name}\n"
(out / f"{archive.name}.sha256").write_text(checksum, encoding="utf-8")
print(checksum, end="")
