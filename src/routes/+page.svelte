<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import AgentMeta from "$lib/AgentMeta.svelte";
  import HelpPanel from "$lib/HelpPanel.svelte";
  import NamePanel from "$lib/NamePanel.svelte";
  import Rail from "$lib/Rail.svelte";
  import Tabs from "$lib/Tabs.svelte";
  import TalkBar from "$lib/TalkBar.svelte";
  import WaitingPanel from "$lib/WaitingPanel.svelte";
  import Wall from "$lib/Wall.svelte";
  import { agentOf, fullName, glyph, startLabel, statusLabel, type Agent } from "$lib/agents";
  import { nextWaiting, waitingList } from "$lib/attention";
  import * as hotkey from "$lib/hotkey";
  import type { Act } from "$lib/talk";
  import * as mic from "$lib/mic";
  import { listConversations, type Conversation } from "$lib/search";
  import { send as sendPieces, type Piece } from "$lib/pictures";
  import { isOwnerNamed, keepTopic, markOwnerNamed, nameChoices } from "$lib/title";
  import { titleName, titleTopic } from "$lib/title";
  import * as store from "$lib/projects";
  import Terminal from "$lib/terminal/Terminal.svelte";
  import { begin, step, target, touch, type Cycle } from "$lib/mru";
  import { drawsWithWebgl, tileSize, type Size } from "$lib/wall";
  import { platformOf, routeKey, type OdynAction } from "$lib/terminal/keys";
  import { isModifier, isTalkKey, keepTalkKey, savedTalkKey, type TalkKey } from "$lib/talkkey";
  import * as pty from "$lib/terminal/pty";

  const platform = platformOf(navigator.platform);
  const FAILURES = {
    "not-found":
      "Claude Code did not start: your login shell found no claude command. Install Claude Code, or add it to the PATH that your shell sets.",
    "not-runnable":
      "Claude Code did not start: your login shell found a claude command, but could not run it.",
  };

  /** A transcript that takes longer than this many ms shows "Transcribing." in the talk bar. */
  const SLOW = 200;

  const RESUME_FAILED = (name: string) =>
    `Claude Code could not resume the conversation of ${name}. Its terminal shows the reason: the conversation may no longer exist. You can start a new conversation in ${name}.`;

  /** The page's side of an agent. Output waits in `queue` until the pane can take it. */
  type Live = { session?: pty.Session; ready: boolean; queue: Uint8Array[] };

  let talk: TalkBar | undefined;
  let projects = $state<store.Project[]>([]);
  /** The project whose agents show in the left bar and on the wall. */
  let projectId = $state<string | null>(null);
  /** Every agent of every project. */
  let agents = $state<Agent[]>([]);
  /** The agent that is open full screen. Null shows the wall. */
  let openId = $state<string | null>(null);
  /** A sentence about something that failed. `project`: the only one where it shows. `retry`:
   * the project to start a new agent in. `fresh`: the agent whose conversation could not be
   * resumed, to start again. */
  let problem = $state<{
    sentence: string;
    project?: string;
    retry?: string;
    fresh?: string;
  } | null>(null);
  /** Why nothing is saved now. It shows until the cause is gone. */
  let unsaved = $state<store.StoreProblem | null>(null);
  /** The project or agent whose name panel shows, and the element the panel hangs under. */
  let editing = $state<{ kind: "project" | "agent"; id: string; anchor: HTMLElement } | null>(null);
  /** The panel that shows under the tab bar: the shortcuts, or the agents that wait. */
  let panel = $state<"help" | "waiting" | null>(null);
  /** True while the talk key or the talk button is held, and the microphone records. */
  let listening = $state(false);
  /** The microphone of the hold that runs now. It is open when this is done. */
  let opening: Promise<void> | null = null;
  /** True from the release of the talk key until its text is there. No new hold starts then. */
  let hearing = false;
  /** True when that takes long enough to see, as at the first use, when the model loads. */
  let transcribing = $state(false);
  /** Why the last hold gave no text. */
  let unheard = $state<string | null>(null);
  /** The keys of the talk hotkey, while Odyn holds them. The help panel lists them. */
  let talkKeys = $state<string | null>(null);
  /** True after the owner asked to remove a project that has agents. */
  let confirming = $state(false);
  /** The agents that were open, the last one first. ⌃Tab walks through them. */
  let recent: string[] = [];
  /** The walk of ⌃Tab. It lasts while ⌃ is held, and `recent` changes only when it ends. */
  let cycle: Cycle | null = null;
  const panes: Record<string, Terminal | undefined> = $state({});
  const live = new Map<string, Live>();
  let main: HTMLElement | undefined;
  // The sizes that a pane last had, open large and as a tile. A new agent starts with one.
  const sizes: { large: Size; tile: Size | null } = { large: { cols: 80, rows: 24 }, tile: null };
  /** The changes of size that the programs do not know yet. */
  const resizing = new Map<string, ReturnType<typeof setTimeout>>();

  const project = $derived(projects.find((project) => project.id === projectId));
  const here = $derived(agents.filter((agent) => agent.project === projectId));
  const open = $derived(agents.find((agent) => agent.id === openId));
  /** The prompt that the open agent's Claude Code suggests, shown in the talk bar. */
  let suggested = $state("");
  /** True while messages wait in the open agent's queue. */
  let queued = $state(false);
  /** The open agent's background shells and agents, such as ["1 shell"]. */
  let background = $state<string[]>([]);
  // An idle pane draws nothing new, so a switch reads its suggestion at once.
  $effect(() => {
    const id = open?.id;
    suggested = untrack(() => (id && panes[id]?.suggestion()) || "");
    queued = untrack(() => Boolean(id && panes[id]?.queued()));
    background = untrack(() => (id && panes[id]?.background()) || []);
  });
  const running = $derived(open?.status === "running");
  /** The agents of every project that wait on the owner, newest first. */
  const waiting = $derived(waitingList(agents));
  const listed = $derived(panel === "waiting" && waiting.length > 0);
  // The list closes with its last entry, so a later wait does not open it again.
  $effect(() => {
    if (panel === "waiting" && !waiting.length) panel = null;
  });
  const editedProject = $derived(projects.find((project) => project.id === editing?.id));
  const editedAgent = $derived(agents.find((agent) => agent.id === editing?.id));

  /** The agent that each project had open full screen when the owner left it. */
  const openIn = new Map<string, string | null>();

  /** Opens a project as the owner left it: on its wall, or on the agent it had open. */
  function show(id: string) {
    if (id === projectId) return;
    if (projectId) openIn.set(projectId, openId);
    projectId = id;
    const kept = openIn.get(id);
    const there = agents.some((agent) => agent.id === kept && agent.project === id);
    openId = kept && there ? kept : null;
    cycle = null;
  }

  /** Opens an agent full screen. */
  function openAgent(id: string) {
    openId = id;
    recent = touch(recent, id);
    cycle = null;
  }

  /** Opens an agent full screen in its own project, from any project. */
  function jump(id: string) {
    const agent = agents.find((agent) => agent.id === id);
    if (!agent) return;
    show(agent.project);
    openAgent(id);
  }

  /** The "next waiting" key: each press opens the next agent that waits on the owner. */
  function openNextWaiting() {
    const next = nextWaiting(waiting, openId);
    if (next) jump(next);
  }

  /** One ⌃Tab or ⌃⇧Tab: a step through the open project's agents, as in the mock. */
  function cycleAgents(by: 1 | -1) {
    const ids = here.map((agent) => agent.id);
    cycle = step(cycle ?? begin(ids, recent, openId), by, ids);
    openId = target(cycle);
  }

  /** ⌃ is released: the agent that the walk stopped on is now the last one used. */
  function endCycle() {
    if (cycle && openId && openId === target(cycle)) recent = touch(recent, openId);
    cycle = null;
  }

  function odyn(action: OdynAction) {
    if (action === "new-agent") return void newAgent();
    if (action === "add-project") return void addProject();
    if (action === "close-agent") return open && close(open.id);
    if (action === "next-waiting") return openNextWaiting();
    if ("cycle" in action) return cycleAgents(action.cycle);
    const wanted = projects[action.project];
    if (wanted) show(wanted.id);
  }

  /** A command for Odyn from the talk bar. It does what the keys and the buttons do. */
  function act(action: Act) {
    if (typeof action === "object" && "open" in action) return openAgent(action.open);
    if (typeof action === "object" && "close" in action) return close(action.close);
    odyn(action);
  }

  /** Asks for a folder and opens it as a project. False when no project was added. */
  async function addProject() {
    const picked = await pty.pickFolder(project?.folder);
    if (!picked) return false;
    try {
      const added = await store.addProject(picked);
      if (!projects.some((known) => known.id === added.id)) projects.push(added);
      show(added.id);
      return true;
    } catch (error) {
      problem = { sentence: String(error) };
      return false;
    }
  }

  function edit(kind: "project" | "agent", id: string, anchor: HTMLElement) {
    confirming = false;
    editing = { kind, id, anchor };
  }

  async function renameProject(id: string, name: string) {
    const renamed = await store.renameProject(id, name);
    projects = projects.map((project) => (project.id === id ? renamed : project));
  }

  async function renameAgent(agent: Agent, name: string) {
    agent.name = (await pty.renameSession(agent.id, name)).name;
    markOwnerNamed(agent.id);
    agent.topic = null;
    keepTopic(agent.id, null);
  }

  /** The last name that each agent's title gave. The title changes many times a second. */
  const titles = new Map<string, string>();

  /** Names the agent after the topic Claude Code gives its conversation. */
  async function titled(id: string, title: string) {
    const name = titleName(title);
    const agent = agents.find((agent) => agent.id === id);
    if (!name || !agent || isOwnerNamed(id)) return;
    const topic = titleTopic(title);
    if (agent.topic !== topic) {
      agent.topic = topic;
      keepTopic(id, topic);
    }
    if (titles.get(id) === name) return;
    titles.set(id, name);
    const choices = nameChoices(name);
    if (choices.includes(agent.name)) return;
    for (const choice of choices) {
      try {
        agent.name = (await pty.renameSession(id, choice)).name;
        return;
      } catch {
        // Another agent of the project has this name. The next choice has a number.
      }
    }
  }

  /** Removes a project. Its agents close with it, so the owner confirms that first. */
  async function removeProject(id: string, say: (sentence: string) => void) {
    const mine = agents.filter((agent) => agent.project === id);
    if (mine.length && !confirming) {
      confirming = true;
      return;
    }
    try {
      await store.removeProject(id, confirming);
    } catch (error) {
      return say(String(error));
    }
    for (const agent of mine) live.delete(agent.id);
    agents = agents.filter((agent) => agent.project !== id);
    openIn.delete(id);
    if (id === projectId) {
      projectId = store.neighbour(projects, id);
      openId = null;
    }
    projects = projects.filter((project) => project.id !== id);
    editing = null;
  }

  /** Renames the store file that cannot be read. The core then saves to a new file. */
  async function setAside() {
    try {
      const aside = await store.setStoreAside();
      problem = { sentence: `The file is now ${aside}. Odyn saves your changes again.` };
    } catch (error) {
      problem = { sentence: String(error) };
    }
  }

  // With no project yet, "Start a new agent" asks for the project's folder first.
  async function newAgent() {
    if (projectId || (await addProject())) await create(projectId!);
  }

  /** Claude Code's saved conversations of the open project, for the search of the left bar. */
  let conversations = $state<Conversation[]>([]);
  async function loadConversations() {
    const of = projectId;
    if (!of) return;
    const found = await listConversations(of).catch(() => []);
    if (of === projectId) conversations = found;
  }
  $effect(() => {
    void projectId;
    conversations = [];
  });

  /** Starts an agent. In the project on screen it opens full screen at once.
   * With `conversation`, the agent continues that saved conversation of Claude Code. */
  async function create(inProject: string, conversation: string | null = null) {
    problem = null;
    const queue: Uint8Array[] = [];
    let id = "";
    let early: pty.Ended | undefined;
    const onOutput = (bytes: Uint8Array) => (id ? write(id, bytes) : queue.push(bytes));
    const onExit = (ended: pty.Ended) => (id ? exited(id, ended, true) : (early = ended));
    try {
      const large = inProject === projectId;
      const size = startSize(large);
      const session = await pty.startClaude(inProject, size, onOutput, onExit, conversation);
      conversations = conversations.filter((one) => one.id !== conversation);
      id = session.info.id;
      live.set(id, { session, ready: false, queue });
      agents.push(agentOf(session.info));
      if (large) openAgent(id);
      if (early) exited(id, early, true);
    } catch (error) {
      fail(String(error), inProject);
    }
  }

  /** Shows why a start failed, on the wall of the agent's project. `again` offers a new agent. */
  function fail(sentence: string, inProject: string, again = true, fresh?: string) {
    problem = { sentence, project: inProject, retry: again ? inProject : undefined, fresh };
    if (inProject === projectId) openId = null;
  }

  function write(id: string, bytes: Uint8Array) {
    const agent = live.get(id);
    if (agent?.ready) panes[id]?.write(bytes);
    else agent?.queue.push(bytes);
  }

  async function paneReady(id: string) {
    await tick();
    const agent = live.get(id);
    if (!agent) return;
    for (const bytes of agent.queue.splice(0)) panes[id]?.write(bytes);
    agent.ready = true;
  }

  function exited(id: string, ended: pty.Ended, fresh = false) {
    const agent = agents.find((agent) => agent.id === id);
    if (!agent) return;
    agent.status = "stopped";
    agent.ended = true;
    agent.exitCode = ended.code;
    if (ended.resume_failed) fail(RESUME_FAILED(agent.name), agent.project, false, id);
    if (!ended.failure) return;
    // A new agent whose Claude Code never ran has nothing to keep. A saved agent stays.
    if (fresh) close(id);
    fail(FAILURES[ended.failure], agent.project, fresh);
  }

  /** Starts Claude Code in a stopped agent where it shows: with its conversation, or a new one. */
  async function restart(agent: Agent, resume = agent.resumable) {
    const { id } = agent;
    problem = null;
    agent.status = "running";
    agent.report = null;
    agent.details = null;
    // The talk bar appears now, and the pane must have its final size before the start.
    await tick();
    const pane = panes[id];
    const mine = live.get(id);
    if (!pane || !mine) return;
    pane.clear();
    const onOutput = (bytes: Uint8Array) => write(id, bytes);
    const onExit = (ended: pty.Ended) => exited(id, ended);
    try {
      const begin = resume ? pty.resumeClaude : pty.restartClaude;
      mine.session = await begin(id, pane.size(), onOutput, onExit);
      // The window can change size while Claude Code starts.
      resized(id, pane.size());
    } catch (error) {
      agent.status = "stopped";
      // A resume that could not even begin also offers a new conversation.
      fail(String(error), agent.project, false, resume ? id : undefined);
    }
  }

  /** Stops the agent's program and removes the agent. The others are not touched.
   * Its conversation stays in Claude Code, and the search of the left bar finds it. */
  function close(id: string) {
    pty.closeSession(id).catch((error) => console.warn("close agent", error));
    keepTopic(id, null);
    live.delete(id);
    agents = agents.filter((agent) => agent.id !== id);
    recent = recent.filter((other) => other !== id);
    if (openId === id) openId = null;
    if (problem?.fresh === id) problem = null;
  }

  /** The size of a new agent's terminal: that of the place where it will show. */
  function startSize(large: boolean): Size {
    if (large) return sizes.large;
    // The wall has 16px of padding on each side.
    return sizes.tile ?? tileSize((main?.clientWidth ?? 0) - 32);
  }

  // A window that is dragged changes every tile many times. Each program hears the last size.
  function resized(id: string, size: Size) {
    if (id === openId) sizes.large = size;
    else sizes.tile = size;
    clearTimeout(resizing.get(id));
    const tell = () => live.get(id)?.session?.resize(size.cols, size.rows);
    resizing.set(id, setTimeout(tell, 40));
  }

  function sendKeys(bytes: string) {
    if (!open || !running) return;
    live.get(open.id)?.session?.write(bytes);
    panes[open.id]?.scrollToBottom();
  }

  /** Sends a command to the open agent, or to a named one of the open project. That one
   * gets the text where it is: no other agent opens. */
  function sendCommand(parts: Piece[], named: string | null) {
    const to = named === null ? open : here.find((agent) => agent.id === named);
    if (!open || !running || to?.status !== "running") return;
    const session = live.get(to.id)?.session;
    if (session) void sendPieces(session, parts, () => panes[to.id]?.boxText() ?? "");
    panes[to.id]?.scrollToBottom();
  }

  /** The talk key or button goes down or up. The app records in between, and then hears. */
  function listen(on: boolean) {
    if (on === listening || (on && (!running || hearing))) return;
    listening = on;
    const failed = (error: unknown) => {
      listening = false;
      unheard = String(error);
    };
    if (on) {
      unheard = null;
      opening = mic.start();
      return void opening.catch(failed);
    }
    if (!opening) return;
    hearing = true;
    let slow: ReturnType<typeof setTimeout> | undefined;
    const settle = () => {
      clearTimeout(slow);
      hearing = transcribing = false;
    };
    // A fast release waits until the microphone is open, so the app can count it as a tap.
    const heard = opening.then(() => {
      slow = setTimeout(() => (transcribing = true), SLOW);
      return mic.stop();
    });
    const shown = heard.then((take) => {
      settle();
      if (take.kind !== "text") return;
      if (!take.text.trim()) unheard = "Odyn heard no words. Say it again, or type.";
      // The text is for the agent that is open. On the wall there is no bar to show it.
      else if (running) void talk?.hear(take.text);
    });
    void shown.catch((error) => (settle(), failed(error)));
  }

  /** Option must be held alone this long before recording starts, so a quick ⌥ shortcut is no talk. */
  const HOLD = 250;
  let talkKey = $state(savedTalkKey());
  let holdWait: ReturnType<typeof setTimeout> | undefined;
  /** The sign of a talk key that types one, until the hold is long enough to talk. */
  let holdSign: string | null = null;
  /** True while a hold of the talk key records. */
  let holdTalks = false;

  function setTalkKey(key: TalkKey) {
    talkKey = key;
    keepTalkKey(key);
  }

  /** A key goes down. The talk key alone begins a hold, and any other key ends it unheard. */
  function holdDown(event: KeyboardEvent) {
    if (!isTalkKey(event, talkKey)) {
      typeHeld();
      return holdUp(true);
    }
    // A key that types waits: a short press types its sign at the release.
    if (!isModifier(talkKey)) event.preventDefault();
    if (event.repeat || holdWait || holdTalks) return;
    holdSign = isModifier(talkKey) ? null : event.key;
    holdWait = setTimeout(() => {
      holdWait = undefined;
      holdSign = null;
      listen(true);
      holdTalks = listening;
    }, HOLD);
  }

  /** A press too short to talk types the key's sign where the cursor is. */
  function typeHeld() {
    if (!holdWait || !holdSign) return;
    const field = document.activeElement;
    // The pane's own hidden field would send the sign to the agent.
    const typed = field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement;
    if (typed && !field.closest(".xterm")) {
      document.execCommand("insertText", false, holdSign);
    }
    holdSign = null;
  }

  /** The talk key comes up: the recording is heard, or dropped when the hold became a shortcut. */
  function holdUp(drop: boolean) {
    clearTimeout(holdWait);
    holdWait = undefined;
    holdSign = null;
    if (!holdTalks) return;
    holdTalks = false;
    if (!drop) return listen(false);
    listening = false;
    void opening?.then(mic.drop).catch((error) => console.warn("drop the recording", error));
  }

  /** The talk hotkey goes down or up, in any app. Odyn comes to the front and listens. */
  function hotkeyed({ down, front }: hotkey.Press) {
    if (!down) return listen(false);
    const to = hotkey.route(front, open ? { name: open.name, running } : null);
    if (to.raise) hotkey.raise().catch((error) => console.warn("come to the front", error));
    if (to.record) listen(true);
    else unheard = to.say;
  }

  /** Puts the keys in the talk bar, unless the owner types in another field or a panel. */
  function focusTalk() {
    if (editing || panel || document.activeElement instanceof HTMLInputElement) return;
    void tick().then(() => talk?.focus());
  }

  // The talk bar takes the keys when an agent opens large, and when the open agent stops working.
  let focusedFor: string | null = null;
  let wasWorking = false;
  $effect(() => {
    const working = !!open && glyph(open) === "working";
    if (openId && (openId !== focusedFor || (wasWorking && !working))) focusTalk();
    focusedFor = openId;
    wasWorking = working;
  });

  // The recording ends when its agent stops or leaves the screen.
  $effect(() => {
    if (!running) listen(false);
  });

  // Keys pressed outside the talk bar. On the wall no agent is open, so no key goes to one.
  function onkeydown(event: KeyboardEvent) {
    // The release of ⌃ can go to another window. The next key without ⌃ ends the walk.
    if (!event.ctrlKey) endCycle();
    if (editing) {
      // A panel is open: Esc closes it, and no key goes to an agent.
      if (event.key === "Escape") editing = null;
      return;
    }
    // The talk key talks also from the talk bar. A short press of a sign key still types it.
    holdDown(event);
    // The talk bar routes its own keys, and gives Odyn's shortcuts to `odyn`.
    // The search field of the left bar takes its own keys too.
    if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement) {
      return;
    }
    const pane = open && panes[open.id];
    const appCursor = pane?.appCursor() ?? false;
    const action = routeKey(event, platform, open ? { at: "pane", appCursor } : { at: "wall" });
    if (action === null) return;
    if (typeof action === "object" && "odyn" in action) {
      event.preventDefault();
      return odyn(action.odyn);
    }
    if (!pane || !running) return;
    event.preventDefault();
    if (action === "focus-talk") talk?.focus();
    else if (action === "copy") pane.copySelection();
    else if (typeof action === "object") sendKeys(action.send);
  }

  // Esc closes the help panel or the waiting list first. It does not go on to the talk bar or to the agent.
  function onkeydowncapture(event: KeyboardEvent) {
    if (!(panel === "help" || listed) || event.key !== "Escape") return;
    panel = null;
    event.preventDefault();
    event.stopPropagation();
  }

  function onkeyup(event: KeyboardEvent) {
    if (event.key === "Control") endCycle();
    if (event.code !== talkKey.code) return;
    typeHeld();
    holdUp(false);
  }

  // A click must not leave the focus on a button: Enter or Space would press it again.
  function onmousedown(event: MouseEvent) {
    if (event.target instanceof Element && event.target.closest("button")) event.preventDefault();
  }

  onMount(() => {
    // The saved agents show as stopped: none starts by itself. After a reload of the
    // page, no pane has the output of a program that still runs, so those stop too.
    void pty.stopAll().then((saved) => {
      for (const info of saved) live.set(info.id, { ready: false, queue: [] });
      agents = saved.map(agentOf);
    });
    void store.listProjects().then((known) => {
      projects = known;
      projectId ??= known[0]?.id ?? null;
    });
    void store.storeProblem().then((known) => (unsaved = known));
    const watching = store.onStoreProblem((now) => (unsaved = now));
    // The hooks of each agent report its status to the core, and the core sends it here.
    const reporting = pty.onStatus(({ id, status }) => {
      const agent = agents.find((agent) => agent.id === id);
      if (agent) agent.report = status;
    });
    // The status line command of each agent reports its folder, model and context use.
    const detailing = pty.onDetails(({ id, details }) => {
      const agent = agents.find((agent) => agent.id === id);
      if (agent) agent.details = details;
    });
    // Files dropped anywhere on the window are typed into the open agent as paths.
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type !== "drop" || !open || !running) return;
      live.get(open.id)?.session?.drop(payload.paths);
      panes[open.id]?.scrollToBottom();
    });
    // The first hook of a new conversation makes its agent resumable.
    const resuming = pty.onResumable((id) => {
      const agent = agents.find((agent) => agent.id === id);
      if (agent) agent.resumable = true;
    });
    void hotkey.info().then((known) => {
      talkKeys = known.label;
      unheard ??= known.problem;
    });
    const talking = hotkey.onPress(hotkeyed);
    const all = [listening, watching, reporting, detailing, resuming, talking];
    return () => all.forEach((on) => void on.then((unlisten) => unlisten()));
  });
</script>

<svelte:window
  {onkeydown}
  {onkeydowncapture}
  {onkeyup}
  {onmousedown}
  onblur={() => (endCycle(), holdUp(true), listen(false))}
/>

<!-- The layout of the mock. -->
<div class="app">
  <Rail
    agents={here}
    {openId}
    onwall={() => (openId = null)}
    oncreate={() => newAgent()}
    onclose={close}
    {conversations}
    onsearch={loadConversations}
    onresume={(conversation) => projectId && create(projectId, conversation)}
    onopen={openAgent}
    onedit={(id, entry) => edit("agent", id, entry)}
  />
  <Tabs
    {projects}
    {agents}
    {platform}
    help={panel === "help"}
    openId={projectId}
    onhelp={() => (panel = panel === "help" ? null : "help")}
    waiting={waiting.length}
    {listed}
    onlist={() => (panel = listed ? null : "waiting")}
    onopen={show}
    onadd={addProject}
    onedit={(id, tab) => edit("project", id, tab)}
  />
  <main id="main" class:staged={open !== undefined} bind:this={main}>
    {#if unsaved}
      <div class="note" role="alert">
        <p>{unsaved.sentence}</p>
        {#if unsaved.unreadable}
          <button class="btn" onclick={setAside}>Set the file aside</button>
        {/if}
      </div>
    {/if}
    {#if unheard}
      <div class="note" role="alert">
        <p>{unheard}</p>
        <button class="btn" onclick={() => (unheard = null)}>Close</button>
      </div>
    {/if}
    {#if open}
      {@const agent = open}
      <header class:waiting={glyph(agent) === "waiting"}>
        <button
          class="tnm"
          title="{fullName(agent)}. Click to rename."
          onclick={(event) => edit("agent", agent.id, event.currentTarget)}>{agent.name}</button
        >
        <span class="tst">
          <span class="st {glyph(agent)}" aria-hidden="true"></span>{statusLabel(agent)}
        </span>
        {#if !running}
          <button class="btn" onclick={() => restart(agent)}>{startLabel(agent)}</button>
        {/if}
        <button class="btn" onclick={() => (openId = null)}>Back</button>
        <AgentMeta {agent} />
      </header>
    {:else if problem && (problem.project ?? projectId) === projectId}
      {@const retry = problem.retry}
      {@const fresh = agents.find((agent) => agent.id === problem?.fresh)}
      <div class="empty" role="alert">
        <p>{problem.sentence}</p>
        {#if retry}
          <button class="btn" onclick={() => create(retry)}>Try again</button>
        {/if}
        {#if fresh && fresh.status !== "running"}
          <button class="btn" onclick={() => restart(fresh, false)}>Start again</button>
        {/if}
        <button class="btn" onclick={() => (problem = null)}>Close</button>
      </div>
    {/if}
    <!-- Every agent keeps one terminal, in its tile, so a hidden agent keeps its text. -->
    <Wall
      {agents}
      {projectId}
      openId={open?.id ?? null}
      onopen={openAgent}
      onstart={restart}
      onclose={close}
    >
      {#snippet terminal(agent, shown)}
        {@const start = startSize(shown === "large")}
        <Terminal
          bind:this={panes[agent.id]}
          active={shown !== "hidden"}
          large={shown === "large"}
          gpu={drawsWithWebgl(shown, agent.project === projectId, here.length)}
          cols={start.cols}
          rows={start.rows}
          onready={() => paneReady(agent.id)}
          onresize={(cols, rows) => resized(agent.id, { cols, rows })}
          onreply={(data) => live.get(agent.id)?.session?.write(data)}
          ontitle={(title) => void titled(agent.id, title)}
          onsuggest={(text) => agent.id === open?.id && (suggested = text)}
          onqueue={(on) => agent.id === open?.id && (queued = on)}
          onbackground={(tasks) => agent.id === open?.id && (background = tasks)}
          onlink={(url) => openUrl(url).catch((error) => console.warn("open link", error))}
        />
      {/snippet}
      {#snippet empty()}
        {#if problem?.retry !== projectId}
          <div class="empty" role="status">
            {#if project}
              <p>No agents are running in {project.name}.</p>
              <button class="btn" onclick={() => newAgent()}>New agent</button>
            {:else}
              <p>No projects yet. Add a project folder to start Claude Code in it.</p>
              <button class="btn" onclick={addProject}>Add project</button>
            {/if}
          </div>
        {/if}
      {/snippet}
    </Wall>
  </main>
  <div id="dock" hidden={!running}>
    <TalkBar
      bind:this={talk}
      {platform}
      agents={here}
      talkKey={talkKey.label}
      around={{ projects, open: open ?? null }}
      ondo={act}
      appCursor={() => (open && panes[open.id]?.appCursor()) ?? false}
      boxText={() => (open && running && panes[open.id]?.boxText()) || ""}
      target={open && running ? open.id : null}
      project={project?.id ?? null}
      suggestion={open && running ? suggested : ""}
      queued={Boolean(open && running && queued)}
      background={open && running ? background : []}
      ontype={(id, bytes) => live.get(id)?.session?.write(bytes)}
      onsend={sendCommand}
      onkey={sendKeys}
      onodyn={odyn}
      live={listening}
      busy={transcribing}
      ontalk={listen}
    />
  </div>
  {#if panel === "help"}<HelpPanel
      {platform}
      {talkKeys}
      {talkKey}
      ontalkkey={setTalkKey}
      onclose={() => (panel = null)}
    />{/if}
  {#if listed}
    <WaitingPanel
      {waiting}
      {projects}
      {openId}
      keys={platform === "mac" ? "⌘J" : "Ctrl+J"}
      onopen={(id) => (jump(id), (panel = null))}
      onclose={() => (panel = null)}
    />
  {/if}
  {#if editing && editedProject}
    {@const edited = editedProject}
    {@const count = agents.filter((agent) => agent.project === edited.id).length}
    <NamePanel
      label="Project name"
      name={edited.name}
      anchor={editing.anchor}
      onrename={(name) => renameProject(edited.id, name)}
      onclose={() => (editing = null)}
    >
      {#snippet children(say)}
        <p class="folder">{edited.folder}</p>
        {#if confirming}<p>{store.removeWarning(edited.name, count)}</p>{/if}
        <button class="btn" type="button" onclick={() => removeProject(edited.id, say)}>
          {confirming ? "Close agents and remove" : "Remove project"}
        </button>
      {/snippet}
    </NamePanel>
  {:else if editing && editedAgent}
    {@const edited = editedAgent}
    <NamePanel
      label="Agent name"
      name={edited.name}
      anchor={editing.anchor}
      onrename={(name) => renameAgent(edited, name)}
      onclose={() => (editing = null)}
    />
  {/if}
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    height: 100%;
  }
  #main {
    grid-column: 2;
    min-height: 0;
    overflow: auto;
    padding: 16px;
  }
  #main.staged {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 0;
    background: var(--well);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 8px 20px;
    border-bottom: 1px solid var(--line);
  }
  .waiting .tst {
    color: var(--wait);
  }
  header :global(.meta) {
    flex-basis: 100%;
    margin: -3px 0 2px;
  }
  .note {
    border-radius: var(--radius-lg);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-bottom: 16px;
    padding: 10px 14px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .note p {
    flex: 1 1 40ch;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .staged .note {
    border-radius: 0;
    margin: 0;
    padding: 8px 20px;
    border-width: 0 0 1px;
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 10px;
    max-width: 60ch;
    margin-bottom: 16px;
    color: var(--dim);
  }
  .empty p {
    margin: 0;
  }
  .folder {
    font: 12px var(--mono);
  }
  #dock {
    position: relative;
    grid-column: 2;
    padding: 10px 16px;
    background: var(--bg);
    border-top: 1px solid var(--line);
  }
  #dock[hidden] {
    display: none;
  }
  @media (max-width: 760px) {
    .app {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto minmax(0, 1fr) auto;
    }
    #main,
    #dock {
      grid-column: 1;
    }
  }
</style>
