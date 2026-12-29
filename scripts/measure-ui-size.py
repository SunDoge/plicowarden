"""Linux release ablation. Only mutate an isolated snapshot of committed sources."""

import csv
import gzip
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "reports/ui-size"
BUILD = [
    "cargo",
    "build",
    "--locked",
    "--release",
    "-p",
    "plicowarden",
    "--features",
    "linux-bundled-freetype",
]


def variants(src):
    entry = "ui.provide(self.appearance.language.resolved(), |ui| self.show_ui(ui));"
    lib = (src / "src/lib.rs").read_text()
    ui = (src / "src/ui/mod.rs").read_text()
    assert lib.count(entry) == 1
    yield "full", lib, ui
    yield "empty", lib.replace(entry, ""), ui
    yield "login", lib.replace("self.show_ui(ui)", "self.show_account(ui)"), ui
    core, count = re.subn(
        r"ActivePane::(Health|Send|Totp|Generator) => self\.show_\w+\(ui\),",
        r"ActivePane::\1 => {},",
        ui,
    )
    assert count == 4
    start = core.index("                if self.show_settings_modal(ui)")
    end = core.index("                self.show_browser_approval(ui);", start)
    yield "core", lib, core[:start] + core[end:]
    yield "symbols", lib, ui


def build_all(tmp):
    src = tmp / "srcdir"
    env = dict(os.environ, CARGO_TARGET_DIR=str(tmp / "build"))
    for name, lib, ui in variants(src):
        dst = tmp / name
        if dst.exists():
            continue
        for file, text in [("src/lib.rs", lib), ("src/ui/mod.rs", ui)]:
            path = src / file
            if path.read_text() != text:
                path.write_text(text)
        flags = (
            ["--config", 'profile.release.package.plicowarden.debug="line-tables-only"']
            if name == "symbols"
            else []
        )
        log = tmp / f"{name}.log"
        with log.open("w") as f:
            result = subprocess.run(
                BUILD + flags, check=False, cwd=src, env=env, stdout=f, stderr=f
            )
        if result.returncode:
            raise RuntimeError(log.read_text()[-2400:])
        shutil.copyfile(tmp / "build/release/plicowarden", dst)
        print("built", name, flush=True)


def main():
    with tempfile.TemporaryDirectory(prefix="pw-ui-size-") as directory:
        tmp = Path(directory)
        src = tmp / "srcdir"
        src.mkdir()
        subprocess.run(
            ["git", "archive", "-o", tmp / "src.tar", "HEAD"], cwd=ROOT, check=True
        )
        subprocess.run(["tar", "xf", tmp / "src.tar", "-C", src], check=True)
        build_all(tmp)
        measure(tmp)


def text_symbols(binary):
    """Attribute aliased code only once. Rust generic functions can mention several crates."""
    symbols = {}
    data = subprocess.check_output(
        ["nm", "-S", "--defined-only", "--demangle=rust", binary], text=True
    )
    for line in data.splitlines():
        parts = line.split(maxsplit=3)
        if len(parts) != 4 or parts[2] not in ("T", "t"):
            continue
        addr, length, _, name = parts
        symbols[addr] = max(symbols.get(addr, (0, "")), (int(length, 16), name))
    return symbols


def groups(symbols):
    patterns = {
        "app": r"\bplicowarden::",
        "sdk": r"\bbitwarden(?:_\w+)?::",
        "gpu": r"\b(?:wgpu(?:_\w+)?|naga)::",
        "widgets": r"\bplico_(?:tree|ui)::",
        "framework": r"\bplico(?:_\w+)?::",
        "other": ".*",
    }
    totals = dict.fromkeys(patterns, 0)
    regex = re.compile(
        "|".join(f"(?P<{k}>{p})" for k, p in list(patterns.items())[:-1])
    )
    for length, name in symbols.values():
        match = regex.search(name)
        group = (
            "app" if "plicowarden::" in name else match.lastgroup if match else "other"
        )
        totals[group] += length
    return totals


def ui_sample(binary):
    # Attribute whole app symbols by their entry address, including inlined callers.
    app = {
        addr: size
        for addr, (size, name) in text_symbols(binary).items()
        if "plicowarden::" in name
    }
    lines = subprocess.check_output(
        ["addr2line", "-a", "-i", "-e", binary], input="\n".join(app) + "\n", text=True
    )
    hits = set()
    for line in lines.splitlines():
        if line.startswith("0x"):
            addr = f"{int(line, 16):016x}"
        elif "/srcdir/src/ui/" in line or line.startswith("src/ui/"):
            hits.add(addr)
    return sum(app[a] for a in hits)


def measure(tmp):
    OUT.mkdir(parents=True, exist_ok=True)
    rows = []
    for name in ("empty", "login", "core", "full", "symbols"):
        binary = tmp / name
        stripped = tmp / f"{name}.bin"
        subprocess.run(["strip", "-o", stripped, binary], check=True)
        sections = subprocess.check_output(["size", "-A", binary], text=True)
        sizes = {
            s.split()[0]: int(s.split()[1])
            for s in sections.splitlines()
            if s.startswith(".")
        }
        row = dict(
            variant=name,
            stripped=stripped.stat().st_size,
            gzip9=len(gzip.compress(stripped.read_bytes(), compresslevel=9, mtime=0))
            if name != "symbols"
            else "",
            text=sizes[".text"],
            rodata=sizes[".rodata"],
            **groups(text_symbols(binary)),
        )
        row["ui_entry_estimate"] = ui_sample(binary) if name == "symbols" else ""
        rows.append(row)
        print(row, flush=True)
    with (OUT / "sizes.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
