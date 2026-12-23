import { binary } from "anvix/cargo";
import { target } from "anvix/platform";
import { packages } from "./rules/packages.ts";
const app = binary({
  name: "plicowarden",
  package: "plicowarden",
  locked: true,
  noDefaultFeatures: true,
  features: target.os === "linux" ? ["linux-bundled-freetype"] : [],
});

packages(app);

binary({
  name: "dev",
  package: "plicowarden",
  bin: "plicowarden",
  profile: "dev",
  locked: true,
  noDefaultFeatures: true,
  features: target.os === "linux" ? ["linux-bundled-freetype"] : [],
});
