import { advance, button, capture, click, expect, recipe, suite } from "../tools/recipes/src/index.ts";
import { demoVault, viewports } from "./fixtures/vault.ts";

export default suite([
  ...viewports.map(viewport => recipe(`pin-setup-${viewport.name}`, {
    state: demoVault({ screen: "pin-setup" }), viewport,
    steps: [
      advance(350), capture("session"),
      click({ role: "checkbox", label: "Require master password on restart" }),
      advance(250), capture("persistent"),
      click(button("Cancel")), expect(button("Save PIN")).absent(),
    ],
  })),
  ...viewports.map(viewport => recipe(`browser-approval-${viewport.name}`, {
    state: demoVault({ screen: "browser-approval" }), viewport,
    steps: [
      expect(button("Deny")).enabled(), advance(350), capture("approval"),
      click(button("Deny")), expect(button("Approve once")).absent(),
    ],
  })),
  ...viewports.map(viewport => recipe(`security-${viewport.name}`, {
    state: demoVault({ screen: "security" }), viewport,
    steps: [
      capture("initial"),
      click({ role: "combobox", label: "Auto-lock after" }), advance(200),
      click({ role: "option", label: "1 minute" }), advance(200),
      click({ role: "combobox", label: "Clear clipboard after" }), advance(200),
      click({ role: "option", label: "10 seconds" }), advance(200),
      click({ role: "switch", label: "Minimize after copying" }), advance(200), capture("configured"),
      click(button("Reset")), capture("reset"),
      click(button("Appearance")), expect(button("Save appearance")).exists(),
      click(button("SSH agent")), expect(button("Save changes")).absent(),
      click(button("Security")), expect(button("Save changes")).enabled(),
    ],
  })),
]);
