<div align="center">

<img src="web/public/icon-192.png" alt="" width="88">

# AnyBot

### 會自己動手的 AI 助理，住在你自己的電腦裡。

操作瀏覽器和桌面、整理檔案、跑指令、照時間上工。<br>
遇到刪除、付款、送出，停下來問你。

[**開始安裝**](#start) · [能做什麼](#features) · [安全](#safety) · [開發](#dev) · [English](README.en.md)

🇹🇼 台灣製造 · macOS · Linux · Windows（試用）

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.webp">
  <img src="docs/readme/hero.webp" alt="AnyBot 的聊天畫面：回答裡有數字卡、長條圖，還有可以直接按的下一步" width="900">
</picture>

</div>

## 交代一句，它去做完

一般的聊天 AI 告訴你怎麼做，AnyBot 直接打開程式去做。你可以這樣說：

> 「把下載資料夾照類型分好，重複的列出來給我看。」
>
> 「打開這個網站，把三款產品的規格整理成 Excel。」
>
> 「每週五下午五點整理這週業績，寫成週報，先給我看草稿。」

| | 一般的聊天 AI | AnyBot |
|---|---|---|
| **做事** | 給你步驟，你自己操作 | 自己操作瀏覽器、桌面程式、檔案和終端機 |
| **時間** | 你問，它才答 | 照排程上工，做完或卡住時通知你 |
| **資料** | 對話放在服務商的帳號裡 | 對話、記憶、設定存在你的主機 |
| **模型** | 用那一家的 | 雲端、本機 Ollama 或你訂閱的 Claude Code、Codex，自己選 |
| **權限** | 看各家產品 | 每個 Bot 一套規則，哪些能做、哪些要問、哪些禁止 |

<a id="features"></a>
## 能做什麼

### 操作瀏覽器和整台電腦

Bot 有自己的 Chromium，會開網頁、點擊、填表、上傳和下載。你可以在旁邊看著它做，隨時接手，再交還給它。

桌面程式也能操作：看畫面、點按鈕、打字、拖曳、開程式。**你一動滑鼠或鍵盤，它就讓開**，等你停手才繼續。Linux 上裝了 Xvfb，還能給 Bot 一個自己的桌面，幾個 Bot 同時做事也不用搶你的螢幕。

<img src="docs/readme/browser.webp" alt="左邊是對話，右邊是 Bot 瀏覽器的即時畫面" width="900">

### 一頁看完，哪件事在等你

「現在」是一張工作看板：想到的事先放著，往右拉 Bot 就開工，做完或要你決定時自己排到「等你」。要選哪一位客戶、能不能刪檔，在這裡直接按。手機瀏覽器打開也一樣。

<table>
<tr>
<td width="74%"><img src="docs/readme/now.webp" alt="「現在」頁：兩件事等你決定，一件正在做"></td>
<td width="26%"><img src="docs/readme/phone.webp" alt="手機上的「現在」頁"></td>
</tr>
</table>

### 排好時間，自己上工

把步驟排成一張圖：讀資料、判斷、交給另一個 Bot、等你確認、通知。可以手動跑、照時間跑，也可以讓別的系統用 Webhook 叫它跑。主機中途重開，會從斷掉的地方接著做。

<img src="docs/readme/automation.webp" alt="每週五業績週報的工作流畫布" width="900">

### 記得你說過的事

聊完以後，它會把值得留的寫成筆記，下次用得到時自己帶上。每一則都看得到、改得了、刪得掉，而且留有舊版本。搜尋同時看關鍵字和意思，繁體簡體都找得到。

<img src="docs/readme/memory.webp" alt="記憶頁：人、專案和主題的筆記" width="900">

### 還有這些

| | |
|---|---|
| **回答可以按** | 圖表、表單、試算、比較卡直接出現在對話裡 |
| **做到驗收通過** | `/goal` 訂下完成條件，做完另外驗收一次，沒過就繼續改；`/plan` 先給你看計畫再動手 |
| **Bot 團隊** | 一個 Bot 可以找另一個幫忙，也可以拉成群組，用 @ 點名 |
| **辦公文件** | 內建做 Word、Excel、PowerPoint、PDF 的技能，也有深度研究和網頁設計 |
| **越用越熟** | 做完一件步驟多的事，會把做法存成技能；也可以在畫面上親手示範一次，讓它寫成技能；也能從 GitHub、網址或 zip 安裝技能 |
| **接上你的工具** | 支援 MCP，本機指令和網址兩種都可以 |
| **好幾台一起用** | 把別台電腦配對成「手腳」，Bot 就能到那台做事 |
| **隨時插話** | 做到一半可以補充或喊停；`/btw` 順便問一句，不打斷它 |
| **語音聊天** | 用說的，它唸給你聽（看瀏覽器支不支援） |
| **知道花了多少** | 每個 Bot、每個服務用了多少 token 和費用 |

<a id="start"></a>
## 三步開始用

**1. 安裝**

macOS、Linux，在終端機貼上：

```sh
curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh
```

Windows 10／11（試用），在 PowerShell 貼上：

```powershell
irm https://raw.githubusercontent.com/igs170911/AnyBot/main/install.ps1 | iex
```

不想用指令？[下載安裝檔](docs/INSTALL.md)，雙擊就能裝。安裝檔還沒有付費簽章，Mac 和 Windows 第一次打開會擋下來，那一頁有寫怎麼放行。

裝好會自己打開。之後要更新，再貼一次同一行，對話和設定都會留著。

> **Windows 還在試用。** 目前只確認裝得起來、能打開。讓 Bot 跑指令、開瀏覽器和操作螢幕，都還沒在真的 Windows 上試過。

**2. 設密碼、接模型**

照畫面走完三步，最後把還原金鑰抄下來，換電腦時會用到。

| 你有什麼 | 選這個 |
|---|---|
| 自己跑的 [Ollama](https://ollama.com) | **區網 Ollama**，會自動找這台和同網段的 |
| API 金鑰 | **雲端 API**：OpenAI、Claude、Gemini、xAI、OpenRouter，或任何相容 OpenAI 的網址 |
| Claude Code 或 Codex 的訂閱 | **Claude Code / Codex**，用這台已經登入的帳號 |

Gemini CLI、Cursor、OpenCode、Grok Build 也能接，進去之後在「管理 → 模型」加。主要模型出錯時，可以自動換到你設好的後備模型。

**3. 說第一句話**

> 把買牛奶、寄包裹、訂車票整理成待辦清單。

要讓 Bot 讀寫檔案、跑指令，在它的設定裡打開「檔案」。

其他裝法（伺服器、手腳、從原始碼建置）、更新和移除見 [安裝說明](docs/INSTALL.md)。

<a id="safety"></a>
## 敢讓它動手，是因為有這些

<img src="docs/readme/approval.webp" alt="核准卡：Bot 想刪檔案，寫明指令、位置和原因，等你按允許或拒絕" width="900">

- **先問再做。** 每個 Bot 可以選「全部問我」「照規則」「全部放行」，預設照規則。照規則時，刪檔案，或是按下付款、刪除、送出這類按鈕，都會先問你。
- **有些地方一開始就關上。** SSH 金鑰、`.env`、`sudo` 預設禁止。AnyBot 自己的資料庫、金鑰和權限規則，就算選「全部放行」也碰不到。
- **指令關在沙盒裡。** Linux 用 Landlock，macOS 用 sandbox-exec，規則擋下的位置，指令也讀不到。在 Linux 上寫程式時，沒有規則說到的指令會關在專案裡、沒有網路地跑，所以不用一直問你。Windows 沒有沙盒，所以「照規則」時每個指令都會問你。
- **秘密不外流。** 密碼和金鑰加密存放，工具輸出裡出現時會遮掉。送出螢幕畫面前，也會盡量遮住卡號和驗證碼。
- **做過什麼都查得到。** 每一步都有紀錄。預設每天自動備份。

> **使用前要知道**
> - 用雲端模型時，送給模型的內容會離開你的電腦，包含它要讀的檔案和畫面。想全部留在自己的網路裡，請接 Ollama。
> - AnyBot 預設讓同一個網路裡的裝置連得到，靠密碼保護。只想自己這台用，到「管理 → 系統」改掉。不要直接把它開到公開的網路上。
> - AI 會出錯。第一次交辦重要的事，請用「全部問我」，並留好備份。

## 它怎麼運作

```mermaid
flowchart LR
  you(["你<br/>桌面程式、瀏覽器、手機"]) <--> host["你的主機<br/>Bot、對話、記憶、工作流"]
  host <-->|想| model["模型<br/>Ollama、雲端 API、<br/>Claude Code、Codex"]
  host -->|要動手| gate{"權限閘<br/>你的規則"}
  gate -->|允許| tools["瀏覽器、桌面、<br/>檔案、指令、MCP"]
  gate -->|要問| you
  gate -->|禁止| stop["擋下，告訴 Bot 原因"]
  tools -.->|配對後| hand["別台電腦（手腳）"]
```

主機是一個執行檔，網頁也包在裡面，資料放在這台的 SQLite，不用另外架資料庫。一則訊息怎麼走、記憶怎麼找，都畫在 [流程圖](docs/FLOWS.md)。

<a id="dev"></a>
## 開發

後端是 Rust，網頁是 React 和 TypeScript，桌面程式是 Tauri。

```sh
make hooks        # clone 後跑一次：每次 commit 前自動檢查
make run          # 建網頁，用測試資料起伺服器
cargo test -p <套件> <名稱>                 # 只跑你改到的
cd web && npm exec --no -- vitest run <檔>  # 網頁測試
./scripts/e2e.sh <規格>.spec.ts             # 只跑你的端對端測試
```

| 想找 | 看這裡 |
|---|---|
| 開發規則、檢查、commit 格式 | [`AGENTS.md`](AGENTS.md)（人和 AI agent 都先讀這份） |
| 模組怎麼接、一個請求怎麼走 | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| 一定要成立的規則，每條都有測試 | [`docs/INVARIANTS.md`](docs/INVARIANTS.md) |
| 畫面規則 | [`docs/UI.md`](docs/UI.md) |

<details>
<summary><b>讓 AI agent 幫你安裝</b></summary>

在 repo 根目錄：

```sh
sh install.sh --print          # 看這台缺什麼（JSON：os、arch、missing、recommended）
sh install.sh app --dry-run    # 預演，不動手
sh install.sh app --yes        # 這台當主機
sh install.sh hands <主機> <配對碼> --yes   # 這台當手腳，連到現有主機
```

配對碼和金鑰不要寫進 repo 或報告。`--print` 只檢查環境，不代表服務已經啟動。

</details>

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

<div align="center">

有問題或想法，歡迎開 [Issue](https://github.com/igs170911/AnyBot/issues)。

<sub>圖片是 AnyBot 的實際畫面，裡面的人名、數字和商店是示範資料。</sub>

</div>
