"""Generate portable deltas from authenticated release archives on Ubuntu."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

REPO = "SunDoge/plicowarden"
GENERATOR = Path("target/debug/examples/generate-delta").resolve()
STABLE = re.compile(r"v(\d+)\.(\d+)\.(\d+)")


def gh(*args):
    return subprocess.check_output(["gh", *args, "--repo", REPO], text=True)


def version(tag):
    return tuple(map(int, STABLE.fullmatch(tag).groups()))


def unpack(tag, platform, work):
    prefix = f"plicowarden-{tag}-{platform}"
    archive = prefix + (".tar.gz" if platform.startswith("linux") else ".zip")
    folder = work / prefix
    folder.mkdir()
    gh("release", "download", tag, "--pattern", archive, "--dir", str(folder))
    path = folder / archive
    proof = json.loads(gh(
        "attestation", "verify", str(path), "--format", "json",
        "--signer-workflow", f"{REPO}/.github/workflows/release-platform.yml",
        "--source-ref", "refs/heads/main",
    ))
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if not any(
        subject["name"] == archive and subject["digest"]["sha256"] == digest
        for entry in proof
        for subject in entry["verificationResult"]["statement"]["subject"]
    ):
        raise ValueError(f"unexpected signed archive: {archive}")
    if archive.endswith(".tar.gz"):
        subprocess.run(["tar", "-xzf", archive, f"{prefix}/plicowarden"], cwd=folder, check=True)
        return folder / prefix / "plicowarden", path.stat().st_size
    subprocess.run(["unzip", "-q", archive], cwd=folder, check=True)
    if platform.startswith("macos"):
        return folder / "Plicowarden.app", path.stat().st_size
    return folder / prefix / "plicowarden.exe", path.stat().st_size


def main(tag, selected):
    releases = json.loads(gh("release", "list", "--limit", "100", "--exclude-drafts",
                             "--exclude-pre-releases", "--json", "tagName"))
    older = [r["tagName"] for r in releases if STABLE.fullmatch(r["tagName"])
             and version(r["tagName"]) < version(tag)]
    if not older:
        return
    previous = max(older, key=version)
    # Earlier releases used universal macOS bundles and a different signing workflow.
    if version(previous) < (0, 1, 6):
        return
    assets = {a["name"] for a in json.loads(gh("release", "view", tag, "--json", "assets"))["assets"]}
    output = Path("release-deltas")
    output.mkdir()
    for platform in ("linux-x86_64", "windows-x86_64", "macos-arm64", "macos-x86_64"):
        group = "macos" if platform.startswith("macos-") else platform
        if selected not in ("all", group):
            continue
        prefix = f"plicowarden-{tag}-{platform}"
        if not any(prefix + suffix in assets for suffix in (".tar.gz", ".zip")):
            continue
        with TemporaryDirectory() as tmp:
            base, _ = unpack(previous, platform, Path(tmp))
            target, full_size = unpack(tag, platform, Path(tmp))
            patch = output / f"{prefix}-from-{previous}.avdelta"
            subprocess.run([GENERATOR, "--base", base, "--target", target, "--output", patch], check=True)
            size = patch.stat().st_size
            print(f"{platform}: {size} patch bytes vs {full_size} archive bytes")
            if size >= full_size:
                patch.unlink()


if __name__ == "__main__":
    main(*sys.argv[1:])
