<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="112" alt="Odyn logo">
</p>

<h1 align="center">Odyn</h1>

<p align="center">One window for all your Claude Code agents, across all your projects.<br>See what each one is doing, and talk to them by voice or keyboard.</p>

## What you get

- A wall of agents. Each project has a tab, and each agent is a tile running the real Claude Code. Open a tile to work with it full screen.
- Status at a glance. Each agent shows if it is working, waiting for you, or done, with its branch, model and context use.
- Talk or type. Hold `\` to speak, or type in the bar. Speech runs on your computer, and your voice is not sent anywhere.
- Claude Code's keys still work. `/` commands, `@` files, pasted pictures, history, and ⌃Enter for queued messages.
- Nothing is lost on restart. Odyn remembers your projects and agents, and resumes each conversation where it stopped.

Press `?` in the app for all keys and spoken commands.

## Run it

You need Claude Code, Rust and Bun.

```sh
make model MODEL=parakeet   # download the speech model
make dev                    # run Odyn
make build                  # build odyn.app
```

## Licence

MIT. See `LICENSE`. The speech models have their own licences, listed in `NOTICE`.
