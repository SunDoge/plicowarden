import { advance, button, capture, key, expect, recipe, suite } from "../tools/recipes/src/index.ts";
import { demoVault, viewports } from "./fixtures/vault.ts";
export default suite(viewports.flatMap(viewport => [false, true].map(opaque => recipe(`dialog-${viewport.name}-${opaque ? "legacy-opaque" : "solid"}`, {
  state: demoVault({ screen: "ssh-approval", opaque }), viewport,
  steps: [advance(250), expect(button("Deny SSH signature")).exists(), capture("open"),
    key("Escape"), expect(button("Allow SSH signature once")).absent(),
    advance(150), expect(button("Allow SSH signature once")).absent()],
}))));
