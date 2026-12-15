<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="112" alt="Odyn logo">
</p>

<h1 align="center">Odyn</h1>

<p align="center">One window for all your Claude Code agents, across all your projects.<br>See what each one is doing, and talk to each one from one bar.</p>

## What you get

- A wall of agents. Each project has a tab, and each agent is a tile running the real Claude Code. Open a tile to work with it full screen.
- Status at a glance. Each agent shows if it is working, waiting for you, or done, with its branch, model and context use.
- One bar for every agent. Type to the open agent, or start with an agent's name to send it there.
- Claude Code's keys still work. `/` commands, `@` files, pasted pictures, history, and ⌃Enter for queued messages.
- Nothing is lost on restart. Odyn remembers your projects and agents, and resumes each conversation where it stopped.

## Run it

You need Claude Code, Rust and Bun.

```sh
make dev     # run Odyn
make build   # build odyn.app
```

## Licence

MIT. See `LICENSE`.
