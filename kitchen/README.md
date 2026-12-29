# The kitchen

The dashboard for a game made with this kit: what waits for the owner, who works on what, what is being built, what is
live, their notes from inside the game, and Build mode's list. It starts empty. Python's own library is all it needs
(`python-pillow` too, for the gallery's small pictures).

```
kitchen/new --name "My game"      once: makes the data folder and the settings, says the address
python3 kitchen/server.py         starts it
```

Then open the address it says. The tools in `scripts/` (`board`, `notes`, `desk`, `dash`, `talk`) find the same settings by themselves.
The game finds the server by `MINDTIDE_SERVER=127.0.0.1:<port>`.

## Rules for agents

- **No agent ever answers, toggles or presses anything on the page, or sends anything to it.** The page is the owner's hand.
  Agents post with `scripts/dash`, `scripts/board` and `scripts/desk`, and read the answers there.
- On one computer the owner and the agents share an address, so whatever is pressed counts as the owner's. That is why
  the first rule has no exception. Every answer keeps its time and where it came from, and "History of answers" shows both.
- An answer counts for looks, plans and going live. Deleting, money, security, permissions and the rules themselves need
  the owner's own word in chat, whatever the settings say.

## Settings

`kitchen/settings.json`, outside git. `settings.example.json` shows every key.

| key | what it is |
|---|---|
| `name` | what the page calls the project; without it, the folder's name |
| `data` | board, notes, answers, talk, Build mode's list and keys. Outside the project, never in git |
| `work` | where agents have their working folders, one each, called after them: `<work>/builder-1` |
| `address`, `port` | where it listens. `127.0.0.1` is this computer alone |
| `home` | networks that may see and press, beside this computer. Only with an `address` that they can reach |
| `names` | other names or addresses the page is opened by. Any other name is refused, for a website could point one of its own here |
| `links` | links at the top of the page |
| `machines` | this computer first. Another one with `ssh` is asked how busy it is; nothing is written there. `toggle` gives it FREE and BUSY |
| `agents_only` | on a computer kept for agents: what is pressed there is shown, but does not count. Another computer needs `cards` for it, the numbers of its network cards (`ip link`): an address may change. Whoever's card can't be seen then, over IPv6 or from another network, doesn't count either |
| `commands` | which tools in `scripts/` do their work on that computer |
| `agents` | `name` as in `--as NAME`, `called` on the page, one with `orchestrator`. `sessions`: names of its Claude Code sessions |

**What an agent says is shown in "Live activity" only for sessions named under `sessions`.** No other log is ever opened. What
looks like a key, a password or an address is left out, but no filter is perfect: open the page to people you trust.

There is no password. Whoever is in `home` can press, so name no network there that strangers are in.

## Two projects on one computer

Each has its own settings, data folder and port; neither knows of the other. Run `kitchen/new` in each.
