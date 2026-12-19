import { advance, button, capture, expect, focus, matrix, recipe, suite } from "../tools/recipes/src/index.ts";
import { demoVault } from "./fixtures/vault.ts";

// Keep the default Linux geometry and both frame policies in the visual baseline.
const windows = [
  { name: "system", width: 1200, height: 800, custom: false },
  { name: "unified", width: 1200, height: 800, custom: true },
  { name: "dark", width: 1200, height: 800, custom: true },
  { name: "compact", width: 820, height: 640, custom: true },
] as const;

export default suite(matrix(windows, ({ name, width, height, custom }) => recipe(name, {
  state: demoVault({ screen: name === "dark" ? "dark" : "vault", custom_titlebar: custom }),
  viewport: { width, height, scale: 1 },
  steps: [
    expect(button("Select GitHub")).exists(), advance(300), capture("vault"),
    focus(button("Select GitHub")), advance(300), capture("active-list"),
    focus(button("Reverse sort")), advance(300), capture("inactive-list"),
  ],
})));
