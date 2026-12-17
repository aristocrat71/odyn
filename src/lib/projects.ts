// Projects: the frontend side of the commands in src-tauri/src/project.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Platform } from "$lib/terminal/keys";

/** A folder with a name. `created_at` is UTC, as RFC 3339 text. */
export type Project = { id: string; name: string; folder: string; created_at: string };

/** Adds a folder as a project. A folder that is already a project gives that project. */
export function addProject(folder: string): Promise<Project> {
  return invoke<Project>("project_add", { folder });
}

/** The projects, in the order of their tabs. */
export function listProjects(): Promise<Project[]> {
  return invoke<Project[]>("project_list");
}

/** The Master project, the first tab. Null when Odyn has no master agent. */
export function masterProject(): Promise<string | null> {
  return invoke<string | null>("project_master");
}

/** A rejection carries a sentence for the owner, for example that the name is in use. */
export function renameProject(id: string, name: string): Promise<Project> {
  return invoke<Project>("project_rename", { id, name });
}

/** Removes a project. With agents in it, the core refuses unless `closeSessions` is set. */
export function removeProject(id: string, closeSessions: boolean): Promise<void> {
  return invoke<void>("project_remove", { id, closeSessions });
}

/** Why the projects and agents are not saved now. `unreadable`: the store file is broken. */
export type StoreProblem = { sentence: string; unreadable: boolean };

export function storeProblem(): Promise<StoreProblem | null> {
  return invoke<StoreProblem | null>("store_problem");
}

/** Calls `on` with each new store problem, and with null when it is over. Gives the unlisten. */
export function onStoreProblem(on: (problem: StoreProblem | null) => void) {
  return listen<StoreProblem | null>("store-problem", (event) => on(event.payload));
}

/** Renames a store file that cannot be read, so Odyn saves again. Gives the file's new path. */
export function setStoreAside(): Promise<string> {
  return invoke<string>("store_set_aside");
}

/** The shortcut shown on the tab at `index`. Only the first nine projects have one. */
export function shortcut(index: number, platform: Platform): string | null {
  if (index >= 9) return null;
  return platform === "mac" ? `⌘${index + 1}` : `Ctrl+${index + 1}`;
}

/** The shortcut of the Master tab. */
export function masterShortcut(platform: Platform): string {
  return platform === "mac" ? "⌘0" : "Ctrl+0";
}

/** The project that opens when the project `id` is removed: the next tab, else the one before. */
export function neighbour(projects: Project[], id: string): string | null {
  const at = projects.findIndex((project) => project.id === id);
  return (projects[at + 1] ?? projects[at - 1])?.id ?? null;
}

/** What removing a project with `count` agents does, as a sentence for the owner. */
export function removeWarning(name: string, count: number): string {
  const agents = count === 1 ? "1 agent" : `${count} agents`;
  return `${name} has ${agents}. Removing the project closes them. The folder stays on disk.`;
}
