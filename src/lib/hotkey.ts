// The talk hotkey: the keys that the owner holds in any app to talk to the open agent.
// The app takes the keys and reports each press. What a press does is decided here.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** The hotkey went down or up. `front`: Odyn's window had the keyboard at that moment. */
export type Press = { down: boolean; front: boolean };

/** The hotkey's keys as the interface shows them, or why Odyn does not hold them. */
export type Info = { label: string | null; problem: string | null };

/** The agent that is open large. Null: Odyn shows the wall. */
export type Open = { name: string; running: boolean } | null;

/**
 * What a press of the hotkey does. `record`: Odyn listens, and the words go into the
 * talk bar of the open agent, where only Enter sends them. `say`: why Odyn does not listen.
 */
export type Route = { raise: boolean; record: boolean; say: string | null };

/** Odyn always comes to the front, so the owner sees that it listens, and then the words. */
export function route(front: boolean, open: Open): Route {
  const raise = !front;
  if (open?.running) return { raise, record: true, say: null };
  const again = "and hold the talk hotkey again.";
  const say = open
    ? `${open.name} is stopped, so Odyn did not listen. Start it, ${again}`
    : `No agent is open, so Odyn did not listen. Open an agent, ${again}`;
  return { raise, record: false, say };
}

export function info(): Promise<Info> {
  return invoke<Info>("hotkey_info");
}

/** Brings Odyn's window to the front. */
export function raise(): Promise<void> {
  return invoke<void>("window_front");
}

/** Calls `on` with each press and release of the hotkey. Gives the unlisten. */
export function onPress(on: (press: Press) => void) {
  return listen<Press>("talk-hotkey", (event) => on(event.payload));
}
