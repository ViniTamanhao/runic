"""Verify a locally built distribution archive in a separate extraction directory."""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import subprocess
import tarfile
import tempfile
import tomllib

TARGETS = {
    "x86_64-unknown-linux-gnu": ("linux-x86_64", None),
    "aarch64-apple-darwin": ("macos-aarch64", "arm64"),
    "x86_64-apple-darwin": ("macos-x86_64", "x86_64"),
}

host = subprocess.check_output(["rustc", "-vV"], encoding="utf-8").split("host: ")[1].splitlines()[0]
if host not in TARGETS:
    raise SystemExit(f"Unsupported verification target {host}")
platform_slug, mac_arch = TARGETS[host]

version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
name = f"runic-{version}-{platform_slug}"
archive = Path("target/dist", f"{name}.tar.gz")

with archive.open("rb") as stream:
    digest = hashlib.file_digest(stream, "sha256").hexdigest()
if Path(f"{archive}.sha256").read_text(encoding="utf-8") != f"{digest}  {archive.name}\n":
    raise SystemExit("Archive checksum mismatch")

with tempfile.TemporaryDirectory() as folder:
    with tarfile.open(archive) as tar:
        tar.extractall(folder, filter="data")
    root = Path(folder, name)
    if mac_arch is not None:
        bundle = root / "Runic.app"
        binary = bundle / "Contents/MacOS/runic"
        plist = bundle / "Contents/Info.plist"
        subprocess.run(["plutil", "-lint", str(plist)], check=True)
        info = plistlib.loads(plist.read_bytes())
        assert info["CFBundleDisplayName"] == "Runic"
        assert info["CFBundleShortVersionString"] == version
        assert info["CFBundleExecutable"] == binary.name
        assert info["CFBundlePackageType"] == "APPL"
        assert info["LSMinimumSystemVersion"] == "13.0"
        subprocess.run(["codesign", "--verify", "--strict", str(bundle)], check=True)
        subprocess.run(["lipo", str(binary), "-verify_arch", mac_arch], check=True)
        res_root = bundle / "Contents/Resources"
    else:
        binary = root / "runic"
        assert binary.read_bytes() == Path("target/release/runic").read_bytes()
        res_root = root

    assert os.access(binary, os.X_OK)
    assert (res_root / "Cargo.lock").read_bytes() == Path("Cargo.lock").read_bytes()
    assert (res_root / "LICENSE").read_bytes() == Path("LICENSE").read_bytes()
    inventory = json.loads((res_root / "licenses/dependencies.json").read_text(encoding="utf-8"))
    assert inventory and all(
        p["notices"] and all((res_root / n).stat().st_size for n in p["notices"])
        for p in inventory
    )
    print(f"Verified {name}, {len(inventory)} dependencies, SHA-256 {digest}")
