// The most recently used order of the agents, for ⌃Tab (FR-U8).

/** A walk through agents while ⌃ is held. `at` is -1 when it began on the wall. */
export type Cycle = { order: string[]; at: number };

/** Puts `id` first in the list of recently used agents. */
export function touch(recent: string[], id: string): string[] {
  return [id, ...recent.filter((other) => other !== id)];
}

/** Starts a walk: the open agent, then the others by last use, then the rest in list order. */
export function begin(ids: string[], recent: string[], open: string | null): Cycle {
  const first = open !== null && ids.includes(open) ? [open] : [];
  const used = recent.filter((id) => ids.includes(id) && !first.includes(id));
  const rest = ids.filter((id) => !first.includes(id) && !used.includes(id));
  return { order: [...first, ...used, ...rest], at: first.length - 1 };
}

/** The agent the walk is on, or null when it is on none. */
export function target(cycle: Cycle): string | null {
  return cycle.order[cycle.at] ?? null;
}

/** Steps on (1) or back (-1), around the ends. `ids` are the agents that exist now. */
export function step(cycle: Cycle, by: 1 | -1, ids: string[]): Cycle {
  const alive = (id: string) => ids.includes(id);
  const added = ids.filter((id) => !cycle.order.includes(id));
  const order = [...cycle.order.filter(alive), ...added];
  if (!order.length) return { order, at: -1 };
  let at = order.indexOf(target(cycle) ?? "");
  if (at < 0) {
    // The walk is on no agent, or its agent was closed: stand between its neighbours.
    const before = cycle.order.slice(0, Math.max(cycle.at, 0)).filter(alive).length;
    at = by > 0 ? before - 1 : before;
  }
  const count = order.length;
  return { order, at: (((at + by) % count) + count) % count };
}
