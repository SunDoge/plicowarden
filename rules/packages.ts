import { genRule, type Source } from "anvix/core";
import { archive, deb } from "anvix/package";
import { target } from "anvix/platform";
import { readToml } from "anvix/toml";

// Normalize checkout permissions before Anvix preserves them in the Linux packages.
function linuxFile(name: string, source: Source, mode = "644") {
  return genRule({
    name: "install_" + name, tool: "install", srcs: [source],
    args: ["-m", mode, "{src:0}", "{out}"], out: name,
  });
}

export function packages(binary: Source) {
  const architecture = target.os === "macos" && target.arch === "aarch64" ? "arm64" : target.arch;
  const manifest = readToml("Cargo.toml") as {
    workspace: { package: { version: string } };
    package: { description: string };
  };
  const version = manifest.workspace.package.version;
  const prefix = `plicowarden-v${version}-${target.os}-${architecture}`;
  const linux = target.os === "linux";
  const program = linux ? linuxFile("binary", binary, "755") : binary;
  const license = linux ? linuxFile("license", "LICENSE") : "LICENSE";
  const readme = linux ? linuxFile("readme", "README.md") : "README.md";
  const windows = target.os === "windows";
  const exe = windows ? "plicowarden.exe" : "plicowarden";

  if (target.os !== "macos") {
    archive({
      name: "portable", prefix, out: prefix + (windows ? ".zip" : ".tar.gz"),
      files: { [exe]: program, "README.md": readme, LICENSE: license },
    });
  }

  if (linux) {
    const files: Record<string, Source> = {
      "usr/bin/plicowarden": program,
      "usr/share/doc/plicowarden/copyright": license,
      "usr/share/doc/plicowarden/README.md": readme,
      "usr/share/applications/plicowarden.desktop": linuxFile("desktop", "packaging/plicowarden.desktop"),
    };
    for (const size of [32, 128, 256, 512, 1024]) {
      const dimensions = `${size}x${size}`;
      files[`usr/share/icons/hicolor/${dimensions}/apps/plicowarden.png`] =
        linuxFile("icon_" + size, `packaging/icons/${dimensions}.png`);
    }
    const installer = deb({
      name: "deb", package: "plicowarden", version, description: manifest.package.description,
      maintainer: "SunDoge <SunDoge@users.noreply.github.com>",
      out: prefix + ".deb", files,
      depends: [
        "libc6", "libgcc-s1", "libfontconfig1", "libgtk-4-1", "libpango-1.0-0",
        "libpangocairo-1.0-0", "libpangoft2-1.0-0", "libwayland-client0", "libx11-6",
        "libxkbcommon0", "libxkbcommon-x11-0",
      ],
    });
    if (architecture === "x86_64") {
      genRule({
        name: "appimage", package: true, out: prefix + ".AppImage",
        tool: "bash", srcs: ["packaging/appimage.sh"],
        args: ["{src:0}", installer, "{out}"],
      });
    }
  } else if (windows) {
    genRule({
      name: "nsis", package: true, out: prefix + "-setup.exe",
      tool: "makensis",
      srcs: ["packaging/installer.nsi", binary, "LICENSE", "packaging/icons/plicowarden.ico"],
      args: ["/NOCD", "/DVERSION=" + version, "/DOUTPUT={out}", "/DBINARY={src:1}",
        "/DLICENSE_FILE={src:2}", "/DICON_FILE={src:3}", "{src:0}"],
    });
  } else if (target.os === "macos") {
    const zip = genRule({
      name: "portable", package: true, out: prefix + ".zip",
      tool: "bash", srcs: ["packaging/macos.sh", binary, "packaging/icons/plicowarden.icns"],
      args: ["{src:0}", "bundle", "{out}", "{src:1}", "{src:2}", version],
    });
    genRule({
      name: "dmg", package: true, out: prefix + ".dmg",
      tool: "bash", srcs: ["packaging/macos.sh"],
      args: ["{src:0}", "image", "{out}", zip],
    });
  }
}
