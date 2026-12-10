// Pictures pasted into the talk bar. The text holds a tag such as "[image 1]" where each
// one goes. Claude Code takes a picture when its path comes as a paste of its own.
import { invoke } from "@tauri-apps/api/core";

export type Picture = { n: number; path: string; url: string };
/** A part of a command: text, or the path of a picture. */
export type Piece = { text: string } | { picture: string };

const TAG = /\[image (\d+)\]/g;
/** The tag that Claude Code shows for a picture it has taken. It may wrap inside the box. */
const TAKEN = /\[Image\s*#\d+\]/g;
const THUMB_HEIGHT = 128;

export const tag = (n: number) => `[image ${n}]`;

/** The number for the next picture. With no pictures left, it starts again at 1. */
export function nextNumber(pictures: Picture[]): number {
  return Math.max(0, ...pictures.map((picture) => picture.n)) + 1;
}

/** The pictures whose tag is still in the text. */
export function kept(text: string, pictures: Picture[]): Picture[] {
  return pictures.filter((picture) => text.includes(tag(picture.n)));
}

/** The text cut at each tag of a known picture, in order. Text pieces are never empty. */
export function pieces(text: string, pictures: Picture[]): Piece[] {
  const out: Piece[] = [];
  let from = 0;
  for (const match of text.matchAll(TAG)) {
    const picture = pictures.find((picture) => picture.n === Number(match[1]));
    if (!picture) continue;
    if (match.index > from) out.push({ text: text.slice(from, match.index) });
    out.push({ picture: picture.path });
    from = match.index + match[0].length;
  }
  if (from < text.length) out.push({ text: text.slice(from) });
  return out;
}

/** How many pictures Claude Code shows in its input box. */
export function taken(box: string): number {
  return box.match(TAKEN)?.length ?? 0;
}

/** Saves the picture to a file of the app. Gives its path. */
export async function save(image: Blob): Promise<string> {
  return invoke<string>("image_save", new Uint8Array(await image.arrayBuffer()));
}

/** A small copy of the picture to show. Only it stays in memory, not the picture. */
export async function thumbnail(image: Blob): Promise<string> {
  const bitmap = await createImageBitmap(image);
  const canvas = document.createElement("canvas");
  canvas.height = Math.min(THUMB_HEIGHT, bitmap.height);
  canvas.width = Math.max(1, Math.round((bitmap.width * canvas.height) / bitmap.height));
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done));
  return blob ? URL.createObjectURL(blob) : "";
}

const WAIT_MS = 3000;
const STEP_MS = 50;

type Target = {
  paste(text: string): Promise<void> | void;
  send(text: string): void;
  write(keys: string): void;
};

/** Sends the pieces in order, and Enter after the last. Claude Code takes a picture a moment
 * after its path comes, so each one waits until the box shows it, or for 3 seconds. */
export async function send(to: Target, parts: Piece[], box: () => string, step = STEP_MS) {
  for (const [at, part] of parts.entries()) {
    const last = at === parts.length - 1;
    if ("text" in part) {
      if (last) to.send(part.text);
      else await to.paste(part.text);
      continue;
    }
    const before = taken(box());
    await to.paste(part.picture);
    for (let waited = 0; waited < WAIT_MS && taken(box()) <= before; waited += step) {
      await new Promise((done) => setTimeout(done, step));
    }
    // Not an empty paste: Claude Code reads that as a paste of the clipboard's picture.
    if (last) to.write("\r");
  }
}
