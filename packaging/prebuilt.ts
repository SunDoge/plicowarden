// CI installs this entry point in the isolated compiled artifact directory.
import { target } from "anvix/platform";
import { packages } from "./rules/packages.ts";

packages(target.os === "windows" ? "plicowarden.exe" : "plicowarden",
  target.os === "macos" ? "universal" : target.arch);
