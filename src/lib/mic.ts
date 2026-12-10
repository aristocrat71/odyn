// The microphone. The app records and turns the sound into text; the page only says when
// the talk key is held, and shows the text.
import { invoke } from "@tauri-apps/api/core";

/** What a hold gave: the words that were said, or nothing because the key was only tapped. */
export type Heard = { kind: "tap" } | { kind: "text"; text: string };

/** Opens the microphone. It fails with a sentence for the owner when it cannot record. */
export function start(): Promise<void> {
  return invoke<void>("mic_start");
}

/** Closes the microphone and drops the recording, which is not turned into text. */
export function drop(): Promise<void> {
  return invoke<void>("mic_drop");
}

/** Closes the microphone and gives the recording as text. Nothing is sent to an agent. */
export function stop(): Promise<Heard> {
  return invoke<Heard>("mic_stop");
}
