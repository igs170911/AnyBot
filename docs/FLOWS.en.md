# AnyBot Flow Charts

[Back to README](../README.en.md) · [繁體中文](FLOWS.md)

Each chart has at most three plain lines under it. You can understand it just by looking. To find where it lives in the code, see the [architecture notes](ARCHITECTURE.md).

- [The life of one message](#chat)
- [You speak while the Bot is still answering](#interject)
- [When the Bot wants to act](#gate)
- [Scheduled workflows](#schedule)
- [How memory is saved and found](#memory)
- [Pairing another computer as a hand](#hand)
- [How auto-update stays safe](#update)

<a id="chat"></a>
## The life of one message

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
  loop until the model stops asking for tools
    Host->>Model: chat, memory, skills, available tools
    Model-->>Host: "I want to use a tool"
    Host->>Host: permission gate check → run → write the result in the journal
  end
  Model-->>Host: write the answer word by word
  Host-->>Screen: push live (SSE)
  Screen-->>You: words grow as they arrive, interactive cards appear at the end
```

- The host writes **everything** in the journal (the event table) in order. The screen just reads it out. So after a refresh, or on another phone, you see the same thing.
- The model can use tools many times in a row. Each time must pass the permission gate first.
- If the first model breaks, AnyBot switches to the backup model you set. If none answers, it tries again by itself after 1, 5, 15 and 60 minutes, and tells you when that did not help either.

<a id="interject"></a>
## You speak while the Bot is still answering

```mermaid
flowchart LR
  busy["The Bot is answering"] --> new["You send another message"]
  new --> pick{"Which one do you pick?"}
  pick -->|Queue| queue["Wait for this round to finish<br/>then answer you"]
  pick -->|Interject now| now["It sees your words on its next step<br/>and adjusts"]
  busy --> stop["You press stop"] --> halt["It stops<br/>tools that are running stop too"]
```

- Messages are never lost. Queued ones are answered one by one, in order.
- If the Bot is asking you a question, what you type is the answer, not a new queued message.

<a id="gate"></a>
## When the Bot wants to act

```mermaid
flowchart TD
  want["The Bot wants to do something<br/>for example: delete a file, open a web page, run a command"] --> mode{"This Bot's mode"}
  mode -->|Ask for all| ask
  mode -->|Allow all| yes
  mode -->|By rules| rule{"Check your rules"}
  rule -->|Block| no["❌ Blocked, tells the Bot why"]
  rule -->|Allow| yes["✅ Approved, gives a one-time pass"]
  rule -->|Ask me| ask["🙋 An approval card pops up in the chat"]
  ask -->|Allow| yes
  ask -->|Refuse| no
  yes --> sandbox["Run inside a sandbox<br/>can only touch allowed places"]
  sandbox --> result["Result goes back to the Bot"]
  no --> result
```

- In every mode, AnyBot's own folder (database, keys, permission rules) is always blocked.
- A pass works only for "this one time, with these exact settings". It expires after a while. When the job goes to another computer, that computer checks the pass too.
- You can "try" a rule first: type an action and see right away how it would be judged. Nothing really runs.

<a id="schedule"></a>
## Scheduled workflows

```mermaid
flowchart TD
  draw["Lay out cards on the canvas<br/>read a file → tidy up → ask you → send"] --> time["Set the time<br/>for example every Friday 17:00"]
  time --> clock{"Time is up"}
  clock --> run["Start running<br/>branches can run together"]
  run --> confirm{"Hits an 'Ask you' card"}
  confirm -->|you press OK| next["Go on to the next card"]
  next --> done{"Result"}
  done -->|success| ok["✅ Record it, wait for the next time"]
  done -->|failure| fail["❌ Record it"]
  fail -->|once a day at most| fix["🔧 Ask the Bot to find the cause, repair it and run it again"]
  fix -->|it works| ok
  fail -->|two failures in a row| pause["⏸ Pause automatically, tell you why"]
  pause -->|a later run works| time
```

- If the computer was off and missed several runs, it makes up only **one** run after it starts. It will not run many times at once.
- If a run is cut off (for example the host restarts), it picks up where it stopped.
- The shortest gap is 5 minutes.
- A workflow can also start when a web page changes: it looks at a public page now and then, and no model is used while nothing changes. Pages behind a login cannot be watched.

<a id="memory"></a>
## How memory is saved and found

```mermaid
flowchart LR
  subgraph Save
    talk["You finish chatting with the Bot"] --> quiet["After a quiet while<br/>it reads that chat in the background"]
    quiet --> keep["Things worth keeping<br/>become notes"]
    save["You press the bookmark under a reply"] --> keep
  end
  subgraph Find
    q["Next time you ask a question"] --> search["Search two ways at once<br/>① keywords (Traditional and Simplified both work)<br/>② similar meaning"]
    search --> give["Give the notes it found<br/>to the model"]
  end
  keep --> search
```

- Notes are stored on your host. You can view, edit, and delete them on the "Memory" page. Every change keeps a version.
- "Similar meaning" uses a small model that runs on your computer. It is downloaded the first time it is needed.

<a id="hand"></a>
## Pairing another computer as a hand

```mermaid
sequenceDiagram
  autonumber
  actor You
  participant Host
  participant Hand as Another computer (hand)
  You->>Host: Manage → Machines → Add a machine
  Host-->>You: a one-line command + pairing code (valid 10 minutes, one use)
  You->>Hand: paste anybot join host pairing-code
  Hand->>Host: check in with the pairing code
  Host-->>Hand: give it its own key
  Note over Hand: From now on it trusts only this host<br/>reconnects automatically at startup or login
  Host->>Hand: the Bot wants to do something on this computer (with a pass)
  Hand->>Hand: check the pass, act only if it is valid
  Hand-->>Host: result
```

- If you "Remove" a hand on the host, its key stops working right away, and tools that are running stop too.
- A hand trusts only the host it was paired with, even if the address changes.

<a id="update"></a>
## How auto-update stays safe

```mermaid
flowchart TD
  check["Check the update source once a day"] --> list["Download the release list"]
  list --> sign{"Is the signature right?<br/>(the public key is inside the program)"}
  sign -->|no| drop["❌ Throw it away, no update"]
  sign -->|yes| dl["Download the new version"]
  dl --> hash{"Do the size and SHA-256<br/>match the list?"}
  hash -->|no| drop
  hash -->|yes| askyou["🙋 Ask you if you want to update"]
  askyou -->|OK| backup["Back up your data first"]
  backup --> try["Trial-run the new version"]
  try -->|success| swap["✅ Switch to the new version"]
  try -->|failure| keep["↩ Stay on the old version"]
```

- Only a list signed by someone who holds the release private key is accepted. Files put there by anyone else are never installed.
- Installed versions (`.pkg`, `.deb`…) are handed to the operating system's installer. A single executable replaces itself.
