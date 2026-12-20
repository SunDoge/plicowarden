import { archive, deb, platform } from "anvix/package";
import { version, description, architecture } from "./rules/release.ts";

const prefix = `plicowarden-v${version}-${platform.os}-${architecture}`;
if (platform.os === "macos") {
  // The signature covers Info.plist and Resources. Preserve the signed bundle.
  const files: Record<string, string> = {};
  for (const path of glob(["Plicowarden.app/**"])) files[path] = path;
  archive({ name: "portable", format: "zip", out: prefix + ".zip", files });
} else {
  const windows = platform.os === "windows";
  const binary = windows ? "plicowarden.exe" : "plicowarden";
  archive({
    name: "portable", prefix, out: prefix + (windows ? ".zip" : ".tar.gz"),
    files: { [binary]: binary, "README.md": "README.md", LICENSE: "LICENSE" },
  });
}

if (platform.os === "linux") {
  const files: Record<string, string> = {
    "usr/bin/plicowarden": "plicowarden",
    "usr/share/doc/plicowarden/copyright": "LICENSE",
    "usr/share/doc/plicowarden/README.md": "README.md",
    "usr/share/applications/plicowarden.desktop": "plicowarden.desktop",
  };
  for (const size of [32, 128, 256, 512, 1024]) {
    const dimensions = `${size}x${size}`;
    files[`usr/share/icons/hicolor/${dimensions}/apps/plicowarden.png`] = `icons/${dimensions}.png`;
  }
  deb({
    name: "installer", package: "plicowarden", version, description,
    maintainer: "SunDoge <SunDoge@users.noreply.github.com>",
    out: prefix + ".deb", files,
    depends: [
      "libc6", "libgcc-s1", "libfontconfig1", "libgtk-4-1", "libpango-1.0-0",
      "libpangocairo-1.0-0", "libpangoft2-1.0-0", "libwayland-client0", "libx11-6", "libxkbcommon0", "libxkbcommon-x11-0",
    ],
  });
}
