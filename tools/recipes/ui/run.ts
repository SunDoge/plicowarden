import { parseArgs } from "node:util";
import { dirname, resolve } from "node:path";

const root = resolve(import.meta.dir, "../../..");
const runnerPath = resolve(root, "reports/tyle-ui-host.txt");
const { values } = parseArgs({
  args: Bun.argv.slice(2),
  options: {
    "no-build": { type: "boolean" },
    "test-name-pattern": { type: "string", short: "t" },
  },
});
const filter = values["test-name-pattern"];
let executable: string;
if (values["no-build"]) {
  const cached = Bun.file(runnerPath);
  if (!(await cached.exists())) throw new Error("Build the UI test host first with bun run test:ui.");
  executable = (await cached.text()).trim();
} else {
  const cargo = Bun.spawnSync(
    ["cargo", "build", "--locked", "--example", "ui_test_host", "--message-format=json"],
    { cwd: root, stderr: "inherit", stdout: "pipe" },
  );
  if (cargo.exitCode !== 0) {
    for (const line of cargo.stdout.toString().trim().split("\n").filter(Boolean)) {
      const artifact = JSON.parse(line);
      if (artifact.reason === "compiler-message" && artifact.message.rendered) {
        process.stderr.write(artifact.message.rendered);
      }
    }
    process.exit(cargo.exitCode);
  }
  executable = cargo.stdout.toString().trim().split("\n").map(line => JSON.parse(line))
    .find(artifact => artifact.reason === "compiler-artifact" && artifact.target.name === "ui_test_host"
      && artifact.executable)?.executable;
  if (!executable) throw new Error("Cargo did not report a UI test host executable.");
  const { mkdir } = await import("node:fs/promises");
  await mkdir(dirname(runnerPath), { recursive: true });
  await Bun.write(runnerPath, executable + "\n");
}

// Only the checked-in Tyle suite is loaded. Bun file discovery would also
// match old workspaces under reports/ when given an unanchored path.
const tests = Bun.spawn([executable, ...(filter ? [filter] : [])], {
  cwd: root,
  stdout: "inherit",
  stderr: "inherit",
});
process.exit(await tests.exited);
