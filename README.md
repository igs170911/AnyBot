<div align="center">

# AnyBot

**在自己的電腦上，養一個會動手幫你做事的 AI 助理。**

🇹🇼 台灣製造 · Made in Taiwan

[第一次使用](#start) · [看懂它怎麼運作](#how) · [給 Agent](#agent) · [English](README.en.md)

<img src="docs/readme/hero.webp" alt="AnyBot 的聊天畫面：Bot 回答裡有可以直接操作的互動卡片" width="900">

</div>

## AnyBot 是什麼？

```mermaid
flowchart LR
  you(["🙋 你"]) -->|打字、按按鈕| web["網頁或桌面程式"]
  web <--> host["🏠 你的主機<br/>Bot、對話、記憶、工作流<br/>全部存在這台"]
  host <-->|問問題| model["🧠 模型服務<br/>OpenAI、Claude、Ollama…"]
  host <-->|動手| tools["🧰 工具<br/>讀檔、瀏覽器、指令、螢幕"]
  host <-.->|配對後| hand["💻 別台電腦（手腳）"]
```

- **你**用網頁或桌面程式跟 Bot 說話。
- **主機**是你自己的電腦，對話、記憶、設定都存在這台。
- **模型服務**負責「想」，AnyBot 負責「做」：讀檔、查網頁、跑指令、操作螢幕。每個動作做不做，由你定的規則決定。

> 用雲端模型時，送給模型的內容（包含它要看的檔案內容）會離開這台電腦。第一次試用建議用公開資料。

## 可以做什麼？

| | |
|:-:|:-:|
| <img src="docs/readme/chat.webp" alt="對話裡的比較表和試算" width="420"><br/>**回答會動**：比較表、待辦、試算可以直接按 | <img src="docs/readme/approval.webp" alt="Bot 要動手前跳出核准卡" width="420"><br/>**動手前先問你**：危險的動作要你按「允許」 |
| <img src="docs/readme/automation.webp" alt="工作流畫布" width="420"><br/>**排成工作流**：每週五自動整理、先給你看草稿 | <img src="docs/readme/memory.webp" alt="記憶筆記" width="420"><br/>**會記事情**：筆記存起來，以後問得到 |

<a id="start"></a>
## 第一次使用：三步

**① 安裝**：在 Mac 或 Linux 打開終端機，貼上：

```sh
git clone https://github.com/igs170911/AnyBot.git
cd AnyBot
sh install.sh app
```

**② 設定**：從應用程式打開 **AnyBot**，設一組密碼，再接上一個模型服務。

| 設密碼 | 接模型 |
|:-:|:-:|
| <img src="docs/readme/setup-password.webp" alt="設定密碼畫面" width="420"> | <img src="docs/readme/setup-model.webp" alt="接模型畫面" width="420"> |

**③ 說第一句話**：試試「把買牛奶、寄包裹、訂車票整理成待辦清單」。

想讓 Bot 操作另一台電腦？在那台跑 `anybot join <主機> <配對碼>` 就好，詳見[流程圖：配對手腳](docs/FLOWS.md#hand)。
Windows、`.pkg`、`.deb`、`.rpm` 安裝包見 [docs/INSTALL.md](docs/INSTALL.md)。

<a id="how"></a>
## 看懂它怎麼運作

### 一則訊息的一生

```mermaid
sequenceDiagram
  autonumber
  actor 你
  participant 畫面
  participant 主機
  participant 模型
  你->>畫面: 打字、按送出
  畫面->>主機: 送出訊息
  主機->>主機: 記進日記本（事件表）
  主機->>模型: 把對話、記憶、可用工具交給它
  模型-->>主機: 「我想用工具讀這個檔案」
  主機->>主機: 權限閘檢查（見下一張圖）
  主機->>模型: 把讀到的內容交回去
  模型-->>主機: 一個字一個字寫回答
  主機-->>畫面: 即時推送，字一邊長出來
  畫面-->>你: 看到回答和互動卡片
```

**白話**：主機像一本**日記本**，每件事（你說的話、Bot 想做什麼、做的結果）都照順序寫下來。畫面只是把日記本「念」出來，所以關掉網頁再打開，內容還在；換一台手機打開，看到的也一樣。

### Bot 想動手時

```mermaid
flowchart TD
  want["Bot 想做一件事<br/>例如：刪掉一個檔案"] --> gate{"權限閘<br/>看你定的規則"}
  gate -->|在黑名單| no["❌ 擋下<br/>告訴 Bot 為什麼"]
  gate -->|在白名單| yes["✅ 直接做"]
  gate -->|沒把握| ask["🙋 跳出卡片問你"]
  ask -->|你按允許| yes
  ask -->|你按拒絕| no
  yes --> run["在沙盒裡做<br/>只碰得到允許的資料夾"]
  run --> back["結果交回 Bot"]
  no --> back
```

每個 Bot 有三種模式：**全部問我**、**照規則**、**全部放行**。不管哪一種，AnyBot 自己的資料夾（資料庫、金鑰、權限規則）一律碰不到。

更多流程（定時工作流、記憶、配對手腳、自動更新）都畫在 **[docs/FLOWS.md](docs/FLOWS.md)**。

<a id="agent"></a>
## 給 Agent

> **先讀 [`AGENTS.md`](AGENTS.md)**，它是開發規範的唯一來源：關卡、寫法、資料夾結構、commit 格式都在裡面。

**幫使用者安裝**（在 repo 根目錄）：

```sh
sh install.sh --print          # 看這台缺什麼（JSON：os、arch、missing、recommended）
sh install.sh app --dry-run    # 預演，不動手
sh install.sh app --yes        # 這台當主機（含桌面程式）
sh install.sh hands <主機> <配對碼> --yes   # 這台當手腳，連到現有主機
```

配對碼和金鑰不要寫進 repo 或報告。`--print` 只檢查環境，不代表服務已經啟動。

**開發**：

```sh
make hooks        # clone 後跑一次：每次 commit 自動跑靜態檢查
make run          # 建網頁，用 target/dev-data 起伺服器
cargo test -p <套件> <名稱>                # 只跑你改到的
cd web && npm exec --no -- vitest run <檔>  # 網頁測試
./scripts/e2e.sh <規格>.spec.ts            # 只跑你的 e2e
```

| 想找… | 看這裡 |
|---|---|
| 規則、關卡、commit 格式 | [`AGENTS.md`](AGENTS.md) |
| 模組怎麼接、一個請求怎麼走 | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| 畫面規則（範本、元件、間距） | [`docs/UI.md`](docs/UI.md) |
| 一定要成立的規則和測試 | [`docs/INVARIANTS.md`](docs/INVARIANTS.md) |
| 流程圖 | [`docs/FLOWS.md`](docs/FLOWS.md) |

<details>
<summary><b>資料夾地圖</b></summary>

```mermaid
flowchart TD
  app["app<br/>執行檔"] --> server["server<br/>HTTP、登入、SSE"]
  server --> agent["agent<br/>對話引擎"]
  server --> parts["gate · files · browser · screen · stream<br/>memory · skills · machine · flows · mcp · sandbox"]
  agent --> provider["provider<br/>模型服務"]
  agent --> tools["tools<br/>工具介面"]
  parts --> tools
  tools --> store["store<br/>唯一碰 SQL"]
  store --> core["core<br/>型別，不做 IO"]
  provider --> core
  web["web/<br/>React 網頁"] -.->|HTTP、SSE| server
  desktop["desktop/<br/>Tauri 桌面殼"] -.->|打開網頁| server
```

```
crates/
  core/      型別、設定清單、權限模式、沙盒規則；不做 IO
  store/     唯一碰 SQL 的地方：事件表、設定、帳號、Bot、討論串
  tools/     工具介面（Tool、Gate、Permit、Sandbox…）
  sandbox/   指令沙盒（Landlock、sandbox-exec）
  gate/      權限閘：規則判斷、核准卡、permit 簽章
  files/     檔案和指令工具（讀、改、搜尋、shell、terminal…）
  browser/   瀏覽器工具（browser、web_fetch；Chromium 用 CDP 控制）
  stream/    螢幕即時畫面：H.264 編碼（Cisco openh264）和 WebRTC
  screen/    螢幕操作：computer 工具、元件編號、遮蔽卡號、底層介面和假螢幕
  machine/   多機：主機和手腳、配對、心跳、遠端執行器、use_machine
  mcp/       外接 MCP 伺服器：Bot 用使用者接上的 MCP 工具（stdio 或 HTTP）
  flows/     工作流：卡片和連線、執行引擎（分支同時跑、匯合、中斷後接著跑）
  legacy/    舊資料匯入：只讀舊版資料夾，產生預覽
  update/    更新：簽過的發行清單、下載核對、換掉執行檔（主機和手腳）
  embed/     記憶的內建嵌入模型：第一次用到時下載、本機跑（tract）
  memory/    記憶：筆記、全文搜尋、recall／remember／update_note／forget
  skills/    技能庫、內建技能、use_skill、提示詞裡的技能清單
  provider/  模型服務（OpenAI、Anthropic、外接 Agent）
  agent/     對話引擎：組 prompt、跑一輪、串流、停止、插話、群組
  server/    HTTP：JSON API、SSE、登入、網頁檔
  app/       執行檔：參數、開資料夾、把各模組接起來
web/
  src/lib/       共用的非畫面程式（api、事件串流…）
  src/ui/        共用的畫面元件
  src/features/  一個功能一個資料夾
  src/theme/     設計變數；src/avatar/ 像素頭像；src/i18n/ 畫面文字
  e2e/           Playwright 規格
desktop/         桌面殼（Tauri，自己的 cargo workspace）；`make desktop`
scripts/         檢查、e2e、停止、worktree、Leantime 的腳本
docs/            規範、架構說明、流程圖、安裝包說明
```

</details>
