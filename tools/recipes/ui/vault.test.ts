import { expect, test } from "bun:test";
import { withUi } from "./host.ts";

const phrase = "paperweight-rinsing-pavilion-uncooked-unicycle";

test("TOTP counts down with the virtual clock", async () => {
  await withUi({ screen: "", width: 950, height: 720 }, async ui => {
    expect((await ui.snapshot()).text).toContain("30");
    expect((await ui.advance(1000)).text).toContain("29");
  });
});

for (const width of [420, 1000]) {
  test(`device sign-in clears the passphrase and ignores a late reply at ${width}px`, async () => {
    await withUi({ screen: "login", width, height: 680 }, async ui => {
      await ui.type("Email address", "person@example.invalid");
      await ui.click("Continue");
      await ui.type("Master password", "discarded-fixture");
      await ui.click("Log in with another device");
      const waiting = await ui.inspect();
      const ticket = waiting.pending!;
      expect(waiting.passwordEmpty).toBe(true);
      expect(waiting.commands.at(-1)).toEqual({
        kind: "device_login", email: "person@example.invalid", ticket,
      });
      const event = { kind: "device_fingerprint", ticket, phrase } as const;
      expect((await ui.fixture(event)).text).toContain(phrase);
      expect((await ui.inspect()).busy).toBe(true);

      await ui.click("Cancel sign-in");
      expect((await ui.fixture(event)).text).not.toContain(phrase);
      expect(await ui.inspect()).toMatchObject({
        authenticated: false, busy: false, commands: [{ kind: "disconnect" }],
      });
    });
  });
}

test("device approval shows identity and waits for the worker reply", async () => {
  await withUi({ screen: "login-approval", width: 1440, height: 1000 }, async ui => {
    expect(await ui.inspect()).toMatchObject({ approvals: 1, approvalOpen: true });
    const preview = await ui.snapshot();
    expect(preview.text).toContain("203.0.113.42");
    expect(preview.text).toContain(phrase);
    await ui.click("Approve");
    const waiting = await ui.inspect();
    const id = "018f767d-6d67-7b5a-a281-9a54fd2f15b7";
    expect(waiting).toMatchObject({ approvals: 1, busy: true });
    expect(waiting.commands.at(-1)).toEqual({
      kind: "approval", approve: true, id, ticket: waiting.pending!,
    });
    await ui.fixture({ kind: "approval_answered", ticket: waiting.pending!, id, approved: true });
    expect(await ui.inspect()).toMatchObject({
      approvals: 0, approvalOpen: false, notice: "Sign-in approved.",
    });
    await ui.fixture({ kind: "locked_with_late_approval" });
    expect(await ui.inspect()).toMatchObject({ approvals: 0, approvalOpen: false });
  });
});

test("protected quick copy requires confirmation and can be cancelled after a failed password", async () => {
  await withUi({ screen: "password-reprompt", width: 1440, height: 1000 }, async ui => {
    await ui.click("Copy selected password");
    const copy = await ui.inspect();
    expect(copy.commands.at(-1)).toEqual({ kind: "copy_field", id: "github", field: "password" });
    const prompt = await ui.fixture({ kind: "password_reprompt", ticket: copy.pending!, incorrect: false });
    expect(prompt.controls.some(node => node.label === "Confirm master password")).toBe(true);

    await ui.type("Master password", "synthetic-reprompt");
    await ui.click("Confirm");
    const confirmation = await ui.inspect();
    expect(confirmation.commands.at(-1)).toEqual({
      kind: "confirm_copy", id: "github", field: "password", fixturePasswordMatches: true,
    });
    const error = await ui.fixture({
      kind: "password_reprompt", ticket: confirmation.pending!, incorrect: true,
    });
    expect(error.text).toContain("Incorrect master password.");
    await ui.click("Cancel");
    expect((await ui.inspect()).pending).toBeNull();
    expect((await ui.snapshot()).controls.some(node => node.label === "Confirm master password")).toBe(false);
  });
});

test("the edit form can reveal and hide a saved password", async () => {
  const viewport = { screen: "edit-password", width: 1000, height: 720 };
  const password = "example-editor-password";
  await withUi(viewport, async ui => {
    const hidden = await ui.snapshot();
    expect(hidden.text).not.toContain(password);
    const shown = await ui.click("Show password");
    expect(shown.controls.some(control => control.label === "Hide password")).toBe(true);
    expect(shown.text).not.toContain(password);
    const maskedAgain = await ui.click("Hide password");
    expect(maskedAgain.controls.some(control => control.label === "Show password")).toBe(true);
    await ui.click("Show password");
    await ui.click("Cancel editing");
    await ui.mount(viewport);
    const reopened = await ui.snapshot();
    expect(reopened.controls.some(control => control.label === "Show password")).toBe(true);
    expect(reopened.text).not.toContain(password);
  });
});

test("the sidebar avatar uses the active account's email initial", async () => {
  await withUi({ screen: "folders", width: 1440, height: 1000 }, async ui => {
    const { controls, text } = await ui.snapshot();
    expect(controls.some(control => control.label === "Switch account")).toBe(true);
    const emailIndex = text.indexOf("recipe@example.invalid");
    expect(emailIndex).toBeGreaterThan(0);
    expect(text[emailIndex - 1]).toBe("R");
  });
});
