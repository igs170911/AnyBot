<div align="center">

<img src="web/public/icon-192.png" alt="" width="88">

# AnyBot

### An AI assistant that does the work, on your own computer.

It uses the browser and the desktop, sorts files, runs commands, and works on a schedule.<br>
Before it deletes, pays, or sends, it stops and asks you.

[**Get started**](#start) · [What it does](#features) · [Safety](#safety) · [Development](#dev) · [繁體中文](README.md)

🇹🇼 Made in Taiwan · macOS · Linux · Windows (trial)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.en.webp">
  <img src="docs/readme/hero.en.webp" alt="AnyBot chat: the answer holds figures, a bar chart, and next steps you can click" width="900">
</picture>

</div>

## Say it once, and it gets done

A chat AI tells you how to do something. AnyBot opens the program and does it. You can say:

> "Sort my Downloads folder by type and show me the duplicates."
>
> "Open this site and put the specs of these three products into an Excel file."
>
> "Every Friday at 5 pm, turn this week's sales into a report. Show me the draft first."

| | A typical chat AI | AnyBot |
|---|---|---|
| **Doing** | Gives you steps to follow | Uses the browser, desktop apps, files, and terminal itself |
| **Timing** | Answers when you ask | Works on a schedule and tells you when it is done or stuck |
| **Data** | Chats live in the vendor's account | Chats, memory, and settings live on your host |
| **Models** | That vendor's | Your choice: cloud, local Ollama, or your Claude Code or Codex subscription |
| **Permissions** | Depends on the product | Rules for each Bot: what it may do, must ask about, or can never do |

<a id="features"></a>
## What it does

### Uses the browser and the whole computer

Each Bot has its own Chromium. It opens pages, clicks, fills in forms, uploads, and downloads. You can watch it work, take over at any time, and hand it back.

It works in desktop apps too: it looks at the screen, clicks, types, drags, and opens programs. **Touch your mouse or keyboard and it gets out of the way**, then carries on once you stop. On Linux with Xvfb installed, a Bot can get a desktop of its own, so several can work without fighting over your screen.

<img src="docs/readme/browser.en.webp" alt="A chat on the left and a live view of the Bot's browser on the right" width="900">

### Shows what is waiting for you on one page

"Now" is a board of all your work: write things down for later, drag one to the right and the Bot starts, and it moves to "Waiting for you" when it is done or needs a decision. Pick the customer or approve a deletion right there. It works in your phone's browser too.

<table>
<tr>
<td width="74%"><img src="docs/readme/now.en.webp" alt="The Now page: two things wait for a decision, one is running"></td>
<td width="26%"><img src="docs/readme/phone.en.webp" alt="The Now page on a phone"></td>
</tr>
</table>

### Works on a schedule

Lay the steps out as a picture: read data, check a condition, hand over to another Bot, wait for your OK, notify. Run it by hand, on a schedule, or from another system with a webhook. If the host restarts halfway, it picks up where it stopped.

<img src="docs/readme/automation.en.webp" alt="The canvas of a Friday sales report workflow" width="900">

### Remembers what you told it

After a chat, it writes down what is worth keeping and brings it back when it matters. You can read, edit, and delete every note, and old versions are kept. Search looks at both words and meaning, across Traditional and Simplified Chinese.

<img src="docs/readme/memory.en.webp" alt="The memory page: notes about people, projects, and topics" width="900">

### And more

| | |
|---|---|
| **Answers you can click** | Charts, forms, calculators, and comparison cards appear inside the chat |
| **Works until it passes** | `/goal` sets what "done" means, then a separate check verifies it and sends it back if it falls short; `/plan` shows you the plan first |
| **Teams of Bots** | One Bot can ask another for help, or put several in a group and @ them |
| **Office files** | Built-in skills for Word, Excel, PowerPoint, and PDF, plus deep research and web design |
| **Learns the job** | After a job with many steps, it saves the method as a skill; you can also show it once in the live view and it writes the skill; you can also install skills from GitHub, a URL, or a zip |
| **Connects to your tools** | Supports MCP, over local commands and URLs |
| **Several computers** | Pair another computer as a "hand" and Bots can work there |
| **Speak up any time** | Add a detail or stop it midway; `/btw` asks a side question without interrupting |
| **Voice chat** | Talk, and it reads the answer aloud (if your browser supports it) |
| **Shows the cost** | Tokens and cost for every Bot and every service |

<a id="start"></a>
## Start in three steps

**1. Install**

On macOS or Linux, paste this in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh
```

On Windows 10 or 11 (trial), paste this in PowerShell:

```powershell
irm https://raw.githubusercontent.com/igs170911/AnyBot/main/install.ps1 | iex
```

Prefer not to use commands? [Download an installer](docs/INSTALL.en.md) and double-click it. The installers do not have a paid signature yet, so macOS and Windows block them the first time; that page shows how to allow them.

AnyBot opens by itself when it is done. To update later, paste the same line again. Your chats and settings stay.

> **Windows is still a trial.** So far we have only confirmed that it installs and opens. Bots running commands, using the browser, and controlling the screen have not been tried on a real Windows computer yet.

**2. Set a password, connect a model**

Follow the three steps on screen, then write down the recovery key. You will need it when you move to another computer.

| What you have | Choose |
|---|---|
| Your own [Ollama](https://ollama.com) | **Ollama on your network**: it looks on this computer and your local network |
| An API key | **Cloud API**: OpenAI, Claude, Gemini, xAI, OpenRouter, or any OpenAI-compatible address |
| A Claude Code or Codex subscription | **Claude Code / Codex**: uses the account already signed in on this computer |

Gemini CLI, Cursor, OpenCode, and Grok Build work too; add them later under Manage → Models. If your main model fails, AnyBot can switch to the fallback you set.

**3. Say something**

> Turn these into a to-do list: buy milk, mail the parcel, book train tickets.

To let a Bot read and write files or run commands, turn on "Files" in its settings.

For servers, hands, building from source, updates, and removal, see the [install guide](docs/INSTALL.en.md).

<a id="safety"></a>
## Why you can let it act

<img src="docs/readme/approval.en.webp" alt="An approval card: the Bot wants to delete files; it shows the command, the place, and the reason, and waits for you" width="900">

- **It asks first.** Each Bot is set to "Ask about everything", "Follow the rules", or "Allow everything". The default is to follow the rules, which ask you before deleting files or pressing buttons such as pay, delete, or send.
- **Some places start closed.** SSH keys, `.env` files, and `sudo` are blocked by default. AnyBot's own database, keys, and permission rules stay out of reach even with "Allow everything".
- **Commands run in a sandbox.** Linux uses Landlock and macOS uses sandbox-exec, so a command cannot read what your rules block. Windows has no sandbox, so under "Follow the rules" every command asks you.
- **Secrets stay secret.** Passwords and keys are stored encrypted and hidden when they show up in tool output. AnyBot also tries to cover card numbers and one-time codes before a screenshot is sent.
- **You can see what it did.** Every step is recorded. A backup runs every day by default.

> **Before you start**
> - With a cloud model, what is sent to the model leaves your computer, including the files and screens it needs to read. To keep everything on your own network, use Ollama.
> - By default, other devices on your network can reach AnyBot, protected by your password. To keep it to this computer, change that under Manage → System. Do not put it straight on the public internet.
> - AI makes mistakes. For the first important jobs, use "Ask about everything" and keep a backup.

## How it works

```mermaid
flowchart LR
  you(["You<br/>desktop app, browser, phone"]) <--> host["Your host<br/>Bots, chats, memory, workflows"]
  host <-->|think| model["Model<br/>Ollama, cloud API,<br/>Claude Code, Codex"]
  host -->|act| gate{"Permission gate<br/>your rules"}
  gate -->|allowed| tools["Browser, desktop,<br/>files, commands, MCP"]
  gate -->|ask| you
  gate -->|blocked| stop["Stopped, and the Bot is told why"]
  tools -.->|once paired| hand["Another computer (a hand)"]
```

The host is one executable with the web page inside. Data sits in SQLite on that computer, so there is no database to set up. How a message travels and how memory is searched are drawn in the [flow charts](docs/FLOWS.en.md).

<a id="dev"></a>
## Development

The back end is Rust, the web page is React and TypeScript, and the desktop app is Tauri.

```sh
make hooks        # once after cloning: checks run before every commit
make run          # build the web page and start the server with test data
cargo test -p <crate> <name>                  # only what you changed
cd web && npm exec --no -- vitest run <file>  # web tests
./scripts/e2e.sh <spec>.spec.ts               # only your end-to-end test
```

| Looking for | Look here |
|---|---|
| Development rules, checks, commit format | [`AGENTS.md`](AGENTS.md) (people and AI agents both start here) |
| How modules connect, how a request travels | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| Rules that must always hold, each with a test | [`docs/INVARIANTS.md`](docs/INVARIANTS.md) |
| UI rules | [`docs/UI.md`](docs/UI.md) |

These documents are in Traditional Chinese.

<details>
<summary><b>Let an AI agent install it for you</b></summary>

In the repo root:

```sh
sh install.sh --print          # what this computer is missing (JSON: os, arch, missing, recommended)
sh install.sh app --dry-run    # dry run, changes nothing
sh install.sh app --yes        # this computer is the host
sh install.sh hands <host> <pairing-code> --yes   # this computer is a hand of an existing host
```

Do not put pairing codes or keys in the repo or in reports. `--print` only checks the environment. It does not mean the service has started.

</details>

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

<div align="center">

Questions or ideas? Open an [issue](https://github.com/igs170911/AnyBot/issues).

<sub>The pictures are real AnyBot screens. The names, figures, and shop in them are sample data.</sub>

</div>
