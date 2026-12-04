import { resolve } from "node:path";

export interface View {
  controls: { role: string; label: string | null; disabled: boolean; bounds: number[] }[];
  text: string[];
}

interface State {
  pending: number | null;
  busy: boolean;
  authenticated: boolean;
  passwordEmpty: boolean;
  approvalOpen: boolean;
  approvals: number;
  notice: string;
  commands: { kind: string; ticket?: number; email?: string; id?: string; approve?: boolean; field?: string; fixturePasswordMatches?: boolean }[];
}

type Fixture =
  | { kind: "device_fingerprint"; ticket: number; phrase: string }
  | { kind: "approval_answered"; ticket: number; id: string; approved: boolean }
  | { kind: "locked_with_late_approval" }
  | { kind: "password_reprompt"; ticket: number; incorrect: boolean };

export async function withUi(
  viewport: { screen: string; width: number; height: number },
  run: (ui: ReturnType<typeof connect>) => Promise<void>,
) {
  const ui = connect();
  try {
    await ui.mount(viewport);
    await run(ui);
  } finally {
    await ui.close();
  }
}

function connect() {
  const executable = Bun.env.PLICOWARDEN_UI_TEST_HOST;
  if (!executable) throw new Error("Run the UI suite with bun run test:ui.");
  const child = Bun.spawn([resolve(executable)], { stdin: "pipe", stdout: "pipe", stderr: "inherit" });
  const reader = child.stdout.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";

  async function request<T>(message: object): Promise<T> {
    child.stdin.write(JSON.stringify(message) + "\n");
    await child.stdin.flush();
    while (!buffer.includes("\n")) {
      const next = await reader.read();
      if (next.done) throw new Error(`UI test host closed during ${JSON.stringify(message)}`);
      buffer += next.value;
    }
    const newline = buffer.indexOf("\n");
    const response = JSON.parse(buffer.slice(0, newline)) as { ok: T } | { error: string };
    buffer = buffer.slice(newline + 1);
    if ("error" in response) throw new Error(response.error);
    return response.ok;
  }

  const command = (action: string, fields = {}) =>
    request<View>({ action: "command", command: { action, ...fields } });
  return {
    mount: (viewport: { screen: string; width: number; height: number }) =>
      request<null>({ action: "mount", ...viewport }),
    click: (label: string) => command("click", { role: "button", label }),
    async type(label: string, text: string) {
      await command("focus", { role: "textbox", label });
      return command("text", { text });
    },
    snapshot: () => command("snapshot"),
    advance: (milliseconds: number) => request<View>({ action: "advance", milliseconds }),
    fixture: (event: Fixture) => request<View>({ action: "fixture", event }),
    inspect: () => request<State>({ action: "inspect" }),
    async close() {
      await child.stdin.end();
      const exitCode = await child.exited;
      if (exitCode !== 0) throw new Error(`UI test host exited with status ${exitCode}`);
    },
  };
}
