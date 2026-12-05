// `bun run tauri ...`: the Tauri CLI. A build also puts odyn-cli into the bundle.
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
// The bundle settings are apart: with them, a plain `cargo build` would need the file.
const bundle = join(dirname(fileURLToPath(import.meta.url)), "../src-tauri/tauri.bundle.conf.json");
if (args[0] === "build") args.splice(1, 0, "--config", bundle);
const run = spawnSync(process.execPath, ["x", "tauri", ...args], { stdio: "inherit" });
process.exit(run.status ?? 1);
