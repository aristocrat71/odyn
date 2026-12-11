# Odyn

Odyn is one desktop window for all your Claude Code agents, across all your projects. You see what each agent is doing, and you talk to them by voice or by typing.

Odyn does not replace Claude Code's own interface. Each agent runs the real Claude Code, and Odyn builds the space around it.

## How it works

### Projects and agents

- Each project is a folder on your computer and has a tab at the top of the window.
- Each project can have several agents. An agent is one Claude Code conversation in that project's folder.
- The left bar lists the agents of the open project. Agents that stopped are listed under Stopped, and you can resume them.
- The wall shows all agents of the project as tiles. Open a tile to see that agent full screen.

### Status at a glance

- Each agent shows whether it is working, waiting for you, or done.
- Next to each agent you see its git branch, its model and the part of its context that is full.
- The project tabs show how many agents wait for you, so you know where to go next.

### Talk or type

- The talk bar at the bottom sends your words to the open agent.
- To speak, hold the talk key, say the command, and let go. The talk key is `\` unless you pick another in the `?` panel. A short press still types the key. Odyn writes your words into the talk bar, and you press Enter to send them.
- The speech model runs on your computer. Your voice is not sent anywhere. The model understands English only.
- Type `/` to see Claude Code's commands. The arrow keys choose one, Tab completes it, and Enter runs it.
- Type `@` to mention a file, as in Claude Code. Enter or → picks a file or opens a folder, and ← goes up a folder.
- Paste a picture into the talk bar to send it with your command.
- Some commands are for Odyn itself, such as "new session", "open" with an agent's name, "switch to" with a project's name, and "next waiting".

### Keys

| Key on macOS | What it does |
|---|---|
| Hold `\` | Talk to the open agent. You can pick another talk key |
| ⌘1 to ⌘9 | Switch project |
| ⌃Tab | Cycle through agents, most recent first |
| ⌘J | Go to the next agent that waits for you |
| ⌘T | Start a new agent |
| ⌘O | Add a project |
| Esc | Interrupt the open agent, or close its menu |

Press the `?` button at the top right to see all keys and spoken commands.

### After a restart

Odyn remembers your projects and agents. When you open it again, you can resume each agent's conversation where it stopped.

## Run it

You need Claude Code, Rust and Bun. Then, in this folder:

- `make model MODEL=parakeet` downloads the speech model.
- `make dev` runs Odyn.
- `make build` builds the app. It is then in `target/release/bundle/macos/odyn.app`.
- `make` lists all commands.

## Licence

MIT. See `LICENSE`. The speech models have their own licences, listed in `NOTICE`.
