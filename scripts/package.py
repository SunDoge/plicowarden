#!/usr/bin/env python3
"""Package a native Cargo build or the exact release binary produced by CI."""

import argparse
import hashlib
import json
import os
import platform
import plistlib
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
CACHE = ROOT / ".anvix"
SYSTEM = platform.system()
EXE = "plicowarden.exe" if SYSTEM == "Windows" else "plicowarden"


def run(*args, **kwargs):
    subprocess.run(args, check=True, **kwargs)


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def linux_tool(release, name, checksum):
    path = CACHE / "tools" / name
    path.parent.mkdir(exist_ok=True)
    if not path.exists():
        url = f"https://github.com/{release}/{name}"
        run("curl", "-fsSL", "--retry", "3", url, "-o", path)
    if digest(path) != checksum:
        path.unlink()
        raise SystemExit(f"Invalid SHA-256 for {name}")
    path.chmod(0o755)
    return path


def appimage(stage, prefix):
    deploy = linux_tool(
        "linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1",
        "linuxdeploy-x86_64.AppImage",
        "c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d",
    )
    linux_tool(
        "linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1",
        "linuxdeploy-plugin-appimage-x86_64.AppImage",
        "992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3",
    )
    runtime = linux_tool(
        "AppImage/type2-runtime/releases/download/20251108",
        "runtime-x86_64",
        "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
    )
    # Reuse the Debian payload and pin the runtime instead of downloading continuous.
    run("dpkg-deb", "-x", DIST / f"{prefix}.deb", "AppDir", cwd=stage)
    output = stage / f"{prefix}.AppImage"
    run(
        deploy,
        "--appdir",
        "AppDir",
        "--output",
        "appimage",
        cwd=stage,
        env=dict(
            os.environ,
            APPIMAGE_EXTRACT_AND_RUN="1",
            LDAI_RUNTIME_FILE=str(runtime),
            OUTPUT=str(output),
        ),
    )
    output.replace(DIST / output.name)


def mac_bundle(stage, version):
    contents = stage / "Plicowarden.app/Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    (stage / EXE).rename(contents / "MacOS" / EXE)
    shutil.copy(ROOT / "packaging/icons/plicowarden.icns", contents / "Resources")
    (contents / "Info.plist").write_bytes(
        plistlib.dumps(
            {
                "CFBundleIdentifier": "io.github.sundoge.plicowarden",
                "CFBundleName": "Plicowarden",
                "CFBundleExecutable": EXE,
                "CFBundlePackageType": "APPL",
                "CFBundleVersion": version,
                "CFBundleShortVersionString": version,
                "CFBundleIconFile": "plicowarden.icns",
                "LSMinimumSystemVersion": "13.0",
                "NSHighResolutionCapable": True,
            }
        )
    )
    run("codesign", "--force", "--sign", "-", contents.parent)
    run("codesign", "--verify", "--strict", contents.parent)


def package(stage, binary, architecture):
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["workspace"]["package"]["version"]
    description = manifest["package"]["description"]
    os_name = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}[SYSTEM]
    prefix = f"plicowarden-v{version}-{os_name}-{architecture}"
    # A standalone Anvix project needs neither Cargo nor the SDK on the packaging runner.
    (stage / "rules").mkdir()
    (stage / "rules/release.ts").write_text(
        f"export const version = {json.dumps(version)}, architecture = {json.dumps(architecture)}, "
        f"description = {json.dumps(description)};\n",
        encoding="utf-8",
    )
    for path in [
        "README.md",
        "LICENSE",
        "packaging/BUILD.ts",
        "packaging/plicowarden.desktop",
    ]:
        shutil.copy(ROOT / path, stage)
    shutil.copytree(ROOT / "packaging/icons", stage / "icons")
    shutil.copy(binary, stage / EXE)
    for path in [
        stage / "LICENSE",
        stage / "README.md",
        stage / "plicowarden.desktop",
        *(stage / "icons").glob("*.png"),
    ]:
        path.chmod(0o644)
    if SYSTEM != "Windows":
        (stage / EXE).chmod(0o755)
    if SYSTEM == "Darwin":
        mac_bundle(stage, version)
    run("anvix", "package", "--out-dir", DIST, cwd=stage)
    portable = "tar.gz" if SYSTEM == "Linux" else "zip"
    expected = [portable, "deb"] if SYSTEM == "Linux" else [portable]
    packages = [DIST / f"{prefix}.{extension}" for extension in expected]
    for path in packages:
        checksum = (DIST / f"{path.name}.sha256").read_text(encoding="ascii").split()[0]
        if digest(path) != checksum:
            raise SystemExit(f"Invalid Anvix package checksum for {path.name}")
    if SYSTEM == "Linux":
        if architecture == "x86_64":
            appimage(stage, prefix)
        else:
            return packages
        suffix = "AppImage"
    elif SYSTEM == "Windows":
        compiler = (
            shutil.which("makensis")
            or Path(os.environ["ProgramFiles(x86)"]) / "NSIS/makensis.exe"
        )
        shutil.copy(ROOT / "packaging/installer.nsi", stage)
        run(
            compiler,
            f"/DVERSION={version}",
            f"/DOUTPUT={DIST / prefix}-setup.exe",
            "installer.nsi",
            cwd=stage,
        )
        suffix = "exe"
        prefix += "-setup"
    else:
        image = stage / "image"
        image.mkdir()
        (stage / "Plicowarden.app").rename(image / "Plicowarden.app")
        (image / "Applications").symlink_to("/Applications")
        run(
            "hdiutil",
            "create",
            "-ov",
            "-format",
            "UDZO",
            "-volname",
            "Plicowarden",
            "-srcfolder",
            image,
            DIST / f"{prefix}.dmg",
        )
        suffix = "dmg"
    installer = DIST / f"{prefix}.{suffix}"
    (DIST / f"{installer.name}.sha256").write_text(
        f"{digest(installer)}  {installer.name}\n", encoding="ascii", newline="\n"
    )
    return [*packages, installer]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--compiled", type=Path, help="Directory of prebuilt CI binaries"
    )
    parser.add_argument(
        "--checksums",
        choices=("sha256", "sha256,blake3"),
        default="sha256",
        help="Write SHA-256 alone (default) or also BLAKE3 using b3sum",
    )
    args = parser.parse_args()
    blake3 = args.checksums == "sha256,blake3"
    if blake3 and not shutil.which("b3sum"):
        parser.error("Install b3sum to generate BLAKE3 checksums")
    arch = platform.machine().lower()
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(arch, arch)
    if args.compiled:
        binary = args.compiled / EXE
        if SYSTEM == "Darwin":
            run("lipo", binary, "-verify_arch", "arm64", "x86_64")
            arch = "universal"
    else:
        features = ["--features", "linux-bundled-freetype"] if SYSTEM == "Linux" else []
        run(
            "cargo",
            "build",
            "--locked",
            "--release",
            "-p",
            "plicowarden",
            *features,
            cwd=ROOT,
        )
        binary = Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")) / "release" / EXE
    CACHE.mkdir(exist_ok=True)
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as temp:
        packages = package(Path(temp), binary, arch)
    # Anvix 0.2.2 exports SHA-256 only. Include native installers as well.
    for path in packages:
        sidecar = DIST / f"{path.name}.blake3"
        if blake3:
            checksum = subprocess.check_output(["b3sum", path.name], cwd=DIST)
            sidecar.write_bytes(checksum)
        else:
            # A rebuild with the same version may change the package bytes.
            sidecar.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
