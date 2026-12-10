// The agents that wait on the owner, across all projects (FR-U11), and the walk of
// the "next waiting" key through them (FR-U12).
import { glyph, type Agent } from "$lib/agents";

/** The agents that wait on the owner, newest wait first. Equal times keep the list order. */
export function waitingList(agents: Agent[]): Agent[] {
  const began = (agent: Agent) => Date.parse(agent.report?.since ?? "") || 0;
  return agents.filter((agent) => glyph(agent) === "waiting").sort((a, b) => began(b) - began(a));
}

/**
 * The agent that the "next waiting" key opens: the one after the open agent in `waiting`,
 * around the end. The newest one when the open agent does not wait. Null when none waits.
 */
export function nextWaiting(waiting: Agent[], openId: string | null): string | null {
  if (!waiting.length) return null;
  const at = waiting.findIndex((agent) => agent.id === openId);
  return waiting[(at + 1) % waiting.length].id;
}
