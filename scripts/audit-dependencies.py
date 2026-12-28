"""Keep cargo-audit strict while RustSec catches up with the zbus 5.x backport."""

import json
import subprocess
import tomllib

# Remove this exception when RustSec lists the backport.
# https://github.com/z-galaxy/zbus/releases/tag/zbus-5.19.1
ADVISORY = "RUSTSEC-2026-0724"
BACKPORT = {
    "name": "zbus",
    "version": "5.19.1",
    "source": "registry+https://github.com/rust-lang/crates.io-index",
    "checksum": "2da099b19fd41254aef284ef9072100ec53f8f456bad64bd819155c333253b0b",
}


def only_backport(report):
    findings = report["vulnerabilities"]["list"]
    if len(findings) != 1 or report["warnings"].get("yanked"):
        return False
    finding = findings[0]
    if finding["advisory"]["id"] != ADVISORY or finding["versions"] != {
        "patched": [">=6.9.0"],
        "unaffected": [],
    }:
        return False

    # --ignore applies to the entire lockfile. Never apply it to multiple versions.
    with open("Cargo.lock", "rb") as lock:
        packages = tomllib.load(lock)["package"]
    zbus = [p for p in packages if p["name"] == "zbus"]
    return len(zbus) == 1 and all(
        zbus[0].get(k) == finding["package"].get(k) == v for k, v in BACKPORT.items()
    )


def main():
    audit = ["cargo", "audit", "--deny", "yanked"]
    check = subprocess.run([*audit, "--json"], stdout=subprocess.PIPE)
    if check.returncode not in (0, 1):
        return check.returncode

    # Print the regular audit report against the same database. A failed first
    # pass stays fatal unless the verified backport was the sole finding.
    command = [*audit, "--no-fetch"]
    if check.returncode == 1 and only_backport(json.loads(check.stdout)):
        print(f"::warning::Temporary {ADVISORY} exception for crates.io zbus 5.19.1", flush=True)
        return subprocess.call([*command, "--ignore", ADVISORY])
    return subprocess.call(command) or check.returncode


if __name__ == "__main__":
    raise SystemExit(main())
