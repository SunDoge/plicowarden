import { advance, button, capture, click, expect, fill, recipe, suite, textbox } from "../tools/recipes/src/index.ts";
import { demoVault, viewports } from "./fixtures/vault.ts";

const small = { name: "small", width: 600, height: 500, scale: 1 };
export default suite([viewports[1], small].flatMap(viewport => [
  recipe(`folders-${viewport.name}`, {
    state: demoVault({ screen: "many-folders" }), viewport,
    steps: [advance(250), expect(textbox("New folder name")).exists(),
      fill("New folder name", "Projects"), expect(button("Create folder")).enabled(true),
      capture("folders"), click(button("Done")), advance(250), expect(button("Create folder")).absent()],
  }),
  recipe(`approval-${viewport.name}`, {
    state: demoVault({ screen: "login-approval" }), viewport,
    steps: [advance(250), expect(button("Deny")).exists(), expect(button("Approve")).exists(), capture("approval")],
  }),
]));
