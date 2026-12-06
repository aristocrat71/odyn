// The microphone. The app records and saves; the page only says when the talk key is held.
import { invoke } from "@tauri-apps/api/core";

/** What a hold gave: a saved recording, or nothing because the key was only tapped. */
export type Heard = { kind: "tap" } | { kind: "saved"; seconds: number };

/** Opens the microphone. It fails with a sentence for the owner when it cannot record. */
export function start(): Promise<void> {
  return invoke<void>("mic_start");
}

/** Closes the microphone and saves the recording. */
export function stop(): Promise<Heard> {
  return invoke<Heard>("mic_stop");
}

/** Plays the last recording in the system's own player. */
export function play(): Promise<void> {
  return invoke<void>("mic_play");
}
