// The order of a project's terminal tabs, which needs no page.

/** The tab `step` places from `current`, round the ends. */
export function stepped(ids: string[], current: string, step: 1 | -1): string | undefined {
  const at = ids.indexOf(current);
  if (at < 0) return ids[0];
  return ids[(at + step + ids.length) % ids.length];
}

/** The tab that comes to the front when `closed` goes: the one after it, else the one before. */
export function afterClose(ids: string[], closed: string, front: string | undefined) {
  if (front !== closed) return front;
  const at = ids.indexOf(closed);
  const left = ids.filter((id) => id !== closed);
  return left[Math.min(at, left.length - 1)];
}
