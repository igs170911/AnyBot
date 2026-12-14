<div align="center">

# AnyBot

**An AI assistant that lives on your own computer and does real work for you.**

🇹🇼 Made in Taiwan

[First steps](#start) · [How it works](#how) · [For agents](#agent) · [繁體中文](README.md)

<img src="docs/readme/hero.webp" alt="AnyBot chat screen: the Bot's answer contains interactive cards you can use right away" width="900">

</div>

## What is AnyBot?

```mermaid
flowchart LR
  you(["🙋 You"]) -->|type, click buttons| web["Web page or desktop app"]
  web <--> host["🏠 Your host<br/>Bots, chats, memory, workflows<br/>all stored on this computer"]
  host <-->|ask questions| model["🧠 Model service<br/>OpenAI, Claude, Ollama…"]
  host <-->|take action| tools["🧰 Tools<br/>read files, browser, commands, screen"]
  host <-.->|after pairing| hand["💻 Another computer (a hand)"]
```

- **You** talk to a Bot in the web page or the desktop app.
- The **host** is your own computer. Chats, memory, and settings are all stored there.
- The **model service** does the "thinking". AnyBot does the "doing": reading files, searching the web, running commands, using the screen. Your rules decide whether each action is allowed.

> With a cloud model, what you send to it (including the contents of files it needs to look at) leaves this computer. For your first try, use public data.

## What can it do?

| | |
|:-:|:-:|
| <img src="docs/readme/chat.webp" alt="A comparison table and a calculation in a chat" width="420"><br/>**Answers you can use**: comparison tables, to-do lists, and calculations you can click right away | <img src="docs/readme/approval.webp" alt="An approval card pops up before the Bot acts" width="420"><br/>**Asks before it acts**: for risky actions, you press "Allow once" |
| <img src="docs/readme/automation.webp" alt="Workflow canvas" width="420"><br/>**Runs on a schedule**: tidy up every Friday, and show you a draft first | <img src="docs/readme/memory.webp" alt="Memory notes" width="420"><br/>**Remembers things**: notes are saved, so you can ask about them later |

<a id="start"></a>
## First steps: three steps

**① Install**: On a Mac or Linux, open a terminal and paste:

```sh
git clone https://github.com/igs170911/AnyBot.git
cd AnyBot
sh install.sh app
```

**② Set up**: Open **AnyBot** from your apps. Set a password, then connect a model service.

| Set a password | Connect a model |
|:-:|:-:|
| <img src="docs/readme/setup-password.webp" alt="Set password screen" width="420"> | <img src="docs/readme/setup-model.webp" alt="Connect model screen" width="420"> |

**③ Say your first sentence**: Try "Turn buy milk, mail a package, and book a train ticket into a to-do list".

Want the Bot to use another computer? On that computer, run `anybot join <host> <pairing-code>`. See [Flow chart: pairing a hand](docs/FLOWS.en.md#hand).
For Windows, `.pkg`, `.deb`, and `.rpm` installers, see [docs/INSTALL.en.md](docs/INSTALL.en.md).

<a id="how"></a>
## How it works

### The life of one message

```mermaid
sequenceDiagram
  autonumber
  actor You
  participant Screen
  participant Host
  participant Model
  You->>Screen: type and press send
  Screen->>Host: send the message
  Host->>Host: write it in the journal (event table)
  Host->>Model: hand over the chat, memory, and available tools
  Model-->>Host: "I want to use a tool to read this file"
  Host->>Host: permission gate check (see the next chart)
  Host->>Model: give back what was read
  Model-->>Host: write the answer word by word
  Host-->>Screen: push live, words grow as they arrive
  Screen-->>You: see the answer and interactive cards
```

**In plain words**: The host is like a **journal**. Everything (what you said, what the Bot wanted to do, what happened) is written down in order. The screen just "reads" the journal aloud. So if you close the page and open it again, everything is still there. Open it on another phone and you see the same thing.

### When the Bot wants to act

```mermaid
flowchart TD
  want["The Bot wants to do something<br/>for example: delete a file"] --> gate{"Permission gate<br/>checks your rules"}
  gate -->|on the block list| no["❌ Blocked<br/>tells the Bot why"]
  gate -->|on the allow list| yes["✅ Just do it"]
  gate -->|not sure| ask["🙋 A card pops up and asks you"]
  ask -->|you press Allow| yes
  ask -->|you press Refuse| no
  yes --> run["Do it inside a sandbox<br/>can only touch allowed folders"]
  run --> back["Result goes back to the Bot"]
  no --> back
```

Each Bot has three modes: **Ask for all**, **By rules**, and **Allow all**. In every mode, AnyBot's own folder (database, keys, permission rules) is always off limits.

More flow charts (scheduled workflows, memory, pairing a hand, auto-update) are in **[docs/FLOWS.en.md](docs/FLOWS.en.md)**.

<a id="agent"></a>
## For agents

> **Read [`AGENTS.md`](AGENTS.md) first.** It is the only source of the development rules: checks, coding style, folder layout, and commit format are all in it.

**Install for the user** (in the repo root):

```sh
sh install.sh --print          # see what this computer is missing (JSON: os, arch, missing, recommended)
sh install.sh app --dry-run    # dry run, changes nothing
sh install.sh app --yes        # make this computer a host (includes the desktop app)
sh install.sh hands <host> <pairing-code> --yes   # make this computer a hand, connected to an existing host
```

Do not put pairing codes or keys in the repo or in reports. `--print` only checks the environment. It does not mean the service has started.

**Develop**:

```sh
make hooks        # run once after cloning: runs static checks on every commit
make run          # build the web page and start the server with target/dev-data
cargo test -p <crate> <name>                # run only what you changed
cd web && npm exec --no -- vitest run <file>  # web tests
./scripts/e2e.sh <spec>.spec.ts            # run only your e2e
```

| Looking for… | Look here |
|---|---|
| Rules, checks, commit format | [`AGENTS.md`](AGENTS.md) |
| How modules connect, how one request travels | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| UI rules (templates, components, spacing) | [`docs/UI.md`](docs/UI.md) |
| Rules that must always hold, and their tests | [`docs/INVARIANTS.md`](docs/INVARIANTS.md) |
| Flow charts | [`docs/FLOWS.en.md`](docs/FLOWS.en.md) |

<details>
<summary><b>Folder map</b></summary>

```mermaid
flowchart TD
  app["app<br/>executable"] --> server["server<br/>HTTP, login, SSE"]
  server --> agent["agent<br/>chat engine"]
  server --> parts["gate · files · browser · screen · stream<br/>memory · skills · machine · flows · mcp · sandbox"]
  agent --> provider["provider<br/>model services"]
  agent --> tools["tools<br/>tool interface"]
  parts --> tools
  tools --> store["store<br/>the only place that touches SQL"]
  store --> core["core<br/>types, no IO"]
  provider --> core
  web["web/<br/>React web page"] -.->|HTTP, SSE| server
  desktop["desktop/<br/>Tauri desktop shell"] -.->|opens the web page| server
```

```
crates/
  core/      types, settings list, permission modes, sandbox rules; no IO
  store/     the only place that touches SQL: event table, settings, accounts, Bots, threads
  tools/     tool interface (Tool, Gate, Permit, Sandbox…)
  sandbox/   command sandbox (Landlock, sandbox-exec)
  gate/      permission gate: rule checks, approval cards, permit signing
  files/     file and command tools (read, edit, search, shell, terminal…)
  browser/   browser tools (browser, web_fetch; Chromium is controlled over CDP)
  stream/    live screen view: H.264 encoding (Cisco openh264) and WebRTC
  screen/    screen control: computer tool, element numbers, hiding card numbers, low-level interface and a fake screen
  machine/   many machines: host and hands, pairing, heartbeat, remote runner, use_machine
  mcp/       external MCP servers: Bots use MCP tools the user connected (stdio or HTTP)
  flows/     workflows: cards and links, run engine (branches run together, merge, resume after a break)
  legacy/    old data import: reads the old folder only, makes a preview
  update/    updates: signed release list, download check, replacing the executable (host and hands)
  embed/     built-in embedding model for memory: downloaded on first use, runs locally (tract)
  memory/    memory: notes, full-text search, recall / remember / update_note / forget
  skills/    skill library, built-in skills, use_skill, the skill list in the prompt
  provider/  model services (OpenAI, Anthropic, external agents)
  agent/     chat engine: build the prompt, run a turn, streaming, stop, interject, groups
  server/    HTTP: JSON API, SSE, login, web files
  app/       executable: arguments, open the data folder, wire the modules together
web/
  src/lib/       shared non-UI code (api, event stream…)
  src/ui/        shared UI components
  src/features/  one folder per feature
  src/theme/     design variables; src/avatar/ pixel avatars; src/i18n/ screen text
  e2e/           Playwright specs
desktop/         desktop shell (Tauri, its own cargo workspace); `make desktop`
scripts/         scripts for checks, e2e, stop, worktree, Leantime
docs/            rules, architecture notes, flow charts, installer notes
```

</details>
