import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const runtime = fileURLToPath(new URL("../../runtime", import.meta.url));

// The POM sandbox on Windows hands the plugin its folder through a directory
// junction ("junction" is a plain symlink on the other systems).
test("the launcher runs when it is started through a linked folder", async () => {
  const root = mkdtempSync(join(tmpdir(), "pom-launcher-entry-"));
  try {
    const link = join(root, "runtime");
    symlinkSync(runtime, link, "junction");
    const env = { PATH: process.env.PATH, SYSTEMROOT: process.env.SYSTEMROOT, HOME: root, USERPROFILE: root, TEMP: root, TMP: root, POM_CODE_SERVER_DATA_DIR: join(root, "data") };
    const child = spawn(process.execPath, [join(link, "launcher.mjs")], { cwd: root, env, stdio: ["pipe", "pipe", "ignore"] });
    const exited = once(child, "exit");
    const line = await Promise.race([
      once(createInterface({ input: child.stdout }), "line").then(([text]) => text),
      exited.then(() => "{}"),
    ]);
    child.stdin.end();
    await exited;
    assert.equal(JSON.parse(line).status, "ready");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
