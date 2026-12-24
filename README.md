<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="112" alt="Odyn logo">
</p>

<h1 align="center">Odyn</h1>

<p align="center">One window for all your Claude Code agents, across all your projects.<br>See what each one is doing, and talk to each one from one bar.</p>

## What you get

- A wall of agents: one tab per project, one tile per agent, each running the real Claude Code. Active and stopped sections fold.
- Status per agent: working, waiting or done, with branch, model and context use.
- One bar for all agents. Text goes to the open agent. ↑ and ↓ give history, → takes Claude Code's suggestion.
- Claude Code features still work: `/` commands, `@` files, pasted pictures, queued messages, background tasks.
- A terminal panel per project, with shells in the project folder.
- Search for agents and the saved conversations of closed agents, and resume them.
- Restart-safe: Odyn resumes each conversation.

## The master agent

The Master tab holds one agent that starts and tracks the others. It edits no code.

- Default models: Haiku medium for lookups, Opus medium for routine changes, Opus high for harder work.
- The spanner button, top right, sets the model and effort of the master and of each kind of task.
- At most 8 agents at a time.
- Never answers an agent's permission prompt.
- Relaunch master: new conversation, current instructions. Its agents keep running.
- Prepare handoff: the old master leaves the new one a note of at most 250 words.

It uses `odyn-cli agent`, which also runs in your own terminal. Each command prints one line of JSON.

| Command | What it does |
|---|---|
| `list [--project P] [--status S]` | List agents |
| `show <id>` | One agent, with edited files |
| `search <text> [--project P]` | Find agents |
| `read <id> [--last N]` | Last messages |
| `new --project P --task T [--model M] [--effort E]` | Start an agent |
| `send <id> <text>` | Type into an agent |
| `close <id> [--force]` | Close an agent. A busy one needs `--force` |

## Keys

| macOS | What it does |
|---|---|
| ⌘T | New agent |
| ⌘O | Add project |
| ⌘0 | Master tab |
| ⌘1 to ⌘9 | Open project |
| ⌘J | Next waiting agent |
| ⌃Tab | Recent agents |
| ⌥W | Close agent |
| ⌃Enter | Send queued messages now |
| Esc | Clear the bar. Twice: interrupt the agent |
| ⌃` | Terminal panel |
| ⌘⇧T | New terminal |
| ⌘⇧W | Close terminal |
| ⌘⇧[ and ⌘⇧] | Previous or next terminal |

On Linux and Windows, use Ctrl for ⌘. In a terminal, add Shift.

## Run it

You need Claude Code, Rust and Bun.

```sh
make dev     # run Odyn
make build   # build odyn.app, with odyn-cli
make test    # run all tests
make verify  # run all checks before a commit
```

## Licence

MIT. See `LICENSE`.
