<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="112" alt="Odyn logo">
</p>

<h1 align="center">Odyn</h1>

<p align="center">One window for all your Claude Code agents, across all your projects.<br>See what each one is doing, and talk to each one from one bar.</p>

## What you get

- A wall of agents. Each project has a tab, and each agent is a tile running the real Claude Code. Active and stopped agents have their own sections, and each section folds.
- Status at a glance. Each agent shows if it is working, waiting for you, or done, with its branch, model and context use.
- One bar for every agent. What you type goes to the open agent. ↑ and ↓ go through your history, and → takes the prompt that Claude Code suggests.
- Claude Code's own features still work: `/` commands, `@` files, pasted pictures, queued messages and background tasks. Above the bar, Odyn shows the background tasks of the open agent and the key that sends a queued message.
- A terminal panel under each project. Open plain shells next to your agents, in the project's folder.
- Search. The left bar finds agents and the saved conversations of closed agents, and resumes them.
- Nothing is lost on restart. Odyn remembers your projects and agents, and resumes each conversation where it stopped.

## The master agent

The Master tab holds one Claude Code agent that manages the others. It does not edit code. You tell it what you want, and it starts agents in your projects, follows their work and reports back to you.

- It picks the model and the effort for each agent: Haiku for quick lookups, Sonnet for deeper questions, and Opus for code changes. Opus with effort medium is the default for routine changes, and a higher effort is only for harder work.
- It runs at most 8 agents at a time.
- Odyn tells it when one of its agents waits, finishes or ends.
- It never answers a permission prompt of an agent. Those stay yours.
- "Relaunch master" starts the master again with a new conversation and the current instructions. Its agents keep running. If you select "Prepare handoff", the old master first writes a short note of at most 250 words for the new one.

The master works through `odyn-cli agent`. You can run the same commands in your own terminal:

| Command | What it does |
|---|---|
| `list [--project P] [--status S]` | Shows every agent, with a short card |
| `show <id>` | Shows one agent in full, with the files it edited |
| `search <text> [--project P]` | Finds agents by card, edited files or messages |
| `read <id> [--last N]` | Shows the last messages of an agent |
| `new --project P --task T [--model M] [--effort E]` | Starts an agent with a first prompt |
| `send <id> <text>` | Types a message into an agent |
| `close <id> [--force]` | Closes an agent. Its conversation stays saved. An agent that works needs `--force` |

Each command prints one line of JSON. If Odyn changes the master's instructions while the master runs, each answer also has a `notice` that tells the master to read them again.

## Keys

| macOS | What it does |
|---|---|
| ⌘T | Start a new agent |
| ⌘O | Add a project |
| ⌘0 | Open the Master tab |
| ⌘1 to ⌘9 | Open a project |
| ⌘J | Open the next agent that waits for you |
| ⌃Tab | Go through the agents, most recent first |
| ⌥W | Close the open agent |
| ⌃Enter | Send the queued messages now |
| Esc | Clear and leave the bar. A second Esc interrupts the open agent |
| ⌃` | Show or hide the terminal panel |
| ⌘⇧T | Open a new terminal |
| ⌘⇧W | Close the terminal |
| ⌘⇧[ and ⌘⇧] | Go to the previous or next terminal |

On Linux and Windows, Ctrl takes the place of ⌘. In a terminal, Odyn's own Ctrl keys also need Shift there, because the shell uses Ctrl.

## Run it

You need Claude Code, Rust and Bun.

```sh
make dev     # run Odyn
make build   # build odyn.app, with odyn-cli in it
make test    # run all tests
make verify  # run every check before a commit
```

## Licence

MIT. See `LICENSE`.
