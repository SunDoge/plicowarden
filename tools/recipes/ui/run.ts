import { dirname, resolve } from "node:path";

const root = resolve(import.meta.dir, "../../..");
const runnerPath = resolve(root, "reports/bun-ui-host.txt");
const [flag, ...rest] = Bun.argv.slice(2);
const quick = flag === "--no-build";
const args = quick ? rest : Bun.argv.slice(2);
let executable: string;
if (quick) {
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

const tests = Bun.spawn([process.execPath, "test", "tools/recipes/ui", ...args], {
  cwd: root,
  env: { ...Bun.env, PLICOWARDEN_UI_TEST_HOST: executable },
  stdout: "inherit",
  stderr: "inherit",
});
process.exit(await tests.exited);
