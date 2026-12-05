// Builds odyn-cli, the program that the hooks of Claude Code run. `tauri dev` and
// `tauri build` run this first. Use: bun scripts/build-cli.js [release]
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const release = process.argv[2] === "release";

const host = /^host: (\S+)$/m.exec(spawnSync("rustc", ["-vV"], { encoding: "utf8" }).stdout)?.[1];
if (!host) throw new Error("rustc did not name its host target");
// Tauri names the target when the build is for another machine than this one.
const triple = process.env.TAURI_ENV_TARGET_TRIPLE || host;
const cross = triple !== host;

const args = ["build", "-p", "odyn-cli"];
if (release) args.push("--release");
if (cross) args.push("--target", triple);
const built = spawnSync("cargo", args, { cwd: root, stdio: "inherit" });
if (built.status !== 0) process.exit(built.status ?? 1);

// In development the app finds target/debug/odyn-cli next to its own program.
if (release) {
  const exe = triple.includes("windows") ? ".exe" : "";
  const from = join(root, "target", cross ? triple : "", "release", `odyn-cli${exe}`);
  // The bundle takes an external program by the name `<name>-<target triple>`.
  const to = join(root, "src-tauri", "binaries", `odyn-cli-${triple}${exe}`);
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}
