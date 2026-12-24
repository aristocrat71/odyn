// The owner's model and effort for the master and for each kind of task. The core
// checks them again and keeps them in the store file.
import { invoke } from "@tauri-apps/api/core";

export const MODELS = ["haiku", "sonnet", "opus", "fable"];
export const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

export type Pick = { model: string; effort: string };
export type Models = { master: Pick; quick: Pick; analysis: Pick; major: Pick; critical: Pick };

/** The rows of the panel, in order. */
export const ROWS: { key: keyof Models; label: string }[] = [
  { key: "master", label: "Master" },
  { key: "quick", label: "Quick analysis tasks" },
  { key: "analysis", label: "Major analysis and small code changes" },
  { key: "major", label: "Major code changes" },
  { key: "critical", label: "Critical code changes" },
];

/** The line of the relaunch panel when the owner may also wait. */
export const LATER =
  "Later: the task rows reach the running master now, and its own model at its next relaunch.";

export function changed(saved: Models, edited: Models): boolean {
  return ROWS.some(({ key }) => {
    const [a, b] = [saved[key], edited[key]];
    return a.model !== b.model || a.effort !== b.effort;
  });
}

/** The first row with a value that is not known, as a sentence. Null when all are good. */
export function problem(models: Models): string | null {
  for (const { key, label } of ROWS) {
    const { model, effort } = models[key];
    if (!MODELS.includes(model)) return `${label}: pick a model.`;
    if (!EFFORTS.includes(effort)) return `${label}: pick an effort.`;
  }
  return null;
}

export function loadModels(): Promise<Models> {
  return invoke<Models>("models_get");
}

/** Saves the models. A rejection is a sentence for the owner. */
export function saveModels(models: Models): Promise<Models> {
  return invoke<Models>("models_set", { models });
}
