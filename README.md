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
- Nothing is lost on restart. Odyn remembers your projects and agents, and resumes each conversation where it stopped.

## Keys

| macOS | What it does |
|---|---|
| ⌘T | Start a new agent |
| ⌘O | Add a project |
| ⌘1 to ⌘9 | Open a project |
| ⌘J | Open the next agent that waits for you |
| ⌃Tab | Go through the agents, most recent first |
| ⌥W | Close the open agent |
| ⌃Enter | Send the queued messages now |
| Esc | Clear and leave the bar. A second Esc interrupts the open agent |

On Linux and Windows, Ctrl takes the place of ⌘.

## Run it

You need Claude Code, Rust and Bun.

```sh
make dev     # run Odyn
make build   # build odyn.app
```

## Licence

MIT. See `LICENSE`.
