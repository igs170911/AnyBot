# AnyBot

**在自己的電腦上，養一個能動手幫你工作的 AI 助理。** 你用網頁或桌面程式交代事情，Bot 可以讀檔案、查網頁、整理筆記，還能把重複的工作排成定時任務。你決定它可以用哪些工具、碰哪些資料，哪些動作需要先問你。

[第一次使用](#start) · [交給安裝助手](#agent) · [一則訊息怎麼變成行動](#flow) · [開發與測試](#dev)

## 可以拿來做什麼？

| 你可以直接說 | Bot 能怎麼幫忙 |
| --- | --- |
| 「讀這份會議紀錄，列出誰要做什麼。」 | 整理成能勾選的待辦。點回覆下方的書籤圖示「存成記憶筆記」，以後就能搜尋這則回覆。 |
| 「比較這三份報價，讓我調整數量看總價。」 | 在對話中放比較表和試算工具，適合反覆使用的結果可保留成互動頁面。 |
| 「每週五整理工作資料夾的進度，先給我看草稿。」 | 用工作流串起讀檔、整理和確認，再設定排程。 |

對話和設定由自己的主機保存。**使用雲端模型時，送給模型的內容會離開這台電腦**，包含它處理任務需要的檔案內容。第一次試用建議用公開資料和專用工作資料夾。

<a id="start"></a>
## 第一次使用

1. 在準備長期執行 Bot 的 Mac 或 Linux 電腦上打開終端機，執行下面三行。已有這份原始碼就進入專案資料夾，只執行最後一行。

   ```sh
   git clone https://github.com/igs170911/AnyBot.git
   cd AnyBot
   sh install.sh app
   ```

2. 跟著安裝程式確認需要補裝的工具。從應用程式打開 **AnyBot**，設定登入密碼，依畫面連接模型服務，建立第一個 Bot。模型服務可能需要自己的金鑰或另計費。
3. 試著傳「把買牛奶、寄包裹、訂車票整理成待辦清單」。確認能收到回覆，再按需要開放資料夾或其他工具。

一台電腦就能開始。想讓同一個 Bot 操作另一台電腦時，才需要把那台電腦配對成「手腳」。

## 原生安裝包（開發預覽）

從原始碼打包時，在相應平台執行下表指令。成品在 `target/native/`，打包不會安裝或啟動服務。使用成品的電腦不需要 Rust 或 Node.js。

| 平台 | 開發者打包 | 使用者安裝 |
| --- | --- | --- |
| macOS | `make package-mac` | 雙擊對應架構的 `.pkg`，安裝到啟動磁碟。僅供本機測試，尚未公證 |
| Debian / Ubuntu 桌面 | `make package-deb-desktop` | 在成品目錄執行 `sudo apt install ./anybot-desktop_*.deb`，從選單開啟 |
| Debian / Ubuntu 伺服器 | `make package-deb` | 在成品目錄執行 `sudo apt install ./anybot_*.deb`，用 `anybot status` 確認開機常駐 |
| Windows | Inno Setup 6 的 ISCC.exe 加入 PATH 後執行 `.\\scripts\\native\\windows.ps1` | 雙擊 `AnyBot-Setup.exe`，缺 WebView2 時會連網安裝 |

macOS 和 Windows 安裝時請先離開舊版，完成後在新終端機輸入 `anybot` 開啟 App。初次開啟選擇這台電腦，即可使用本機主機與已授權的工具。操作另一台電腦仍要配對。Mac 登入項目只為安裝當下登入的使用者設定。

Linux 兩個套件擇一，支援 systemd。桌面版需要支援 XDG 自動啟動的桌面，在登入後啟動。伺服器版使用獨立帳號與 `/var/lib/anybot`，不會搬移個人資料。先在受信任網路完成首次密碼設定。兩版都可用 `anybot logs` 看日誌，伺服器版用 `sudo anybot restart` 重啟。若先前用 install.sh 安裝，先移除舊的使用者服務與捷徑，避免它們優先於系統套件。尚未提供 APT 套件庫。

### 手腳常駐與更新

在主機的「管理 → 機器」取得配對指令，在已安裝的電腦執行 `anybot join <主機> <配對碼>`。Linux 伺服器版請加 `sudo`。配對成功後可關閉終端機。macOS 由 LaunchAgent、Linux 由 systemd、Windows 由登入項目恢復連線（Windows 安裝時需勾選登入啟動）。桌面操作仍需使用者登入並授權。配對資料與 Host 分開，舊版手動指定 `--data` 的前景模式仍可用。

- macOS 和 Linux 用 `anybot hand-status` 查詢，`anybot hand-stop` 停止並取消自動啟動，`anybot join` 用原配對恢復。移除 App 前先停手腳。Windows 可在啟動應用程式停用 AnyBot Hand。
- Fedora 桌面用 `make package-rpm-desktop`，伺服器用 `make package-rpm`，需要 rpmbuild。成品可用 `sudo dnf install ./檔名.rpm` 安裝。無套件管理員可用 `make release` 產生的單檔 `target/release/anybot`，單檔本身不會註冊服務。
- 設定更新來源並開啟每天自動檢查後，主機會自動下載適用的新版安裝包，核對 Ed25519 簽章、大小和 SHA-256。確認更新後會先備份。Mac 和 Windows 在主機開啟安裝程式，Linux 顯示已驗證的本機路徑，由管理員用 apt 或 dnf 安裝。更新後重新登入或重啟服務。獨立執行檔保留原有更新和回退機制。安裝版手腳跟著本機套件更新。

### 發行者

- Mac 正式發行用 `sh scripts/native/sign-mac.sh <應用程式簽章身分> <安裝包簽章身分> <公證設定名稱>`，會送 Apple 公證並驗證票證。Windows 用 `scripts/native/windows.ps1 -CertificateThumbprint <指紋> -TimestampUrl <時間戳網址>`，需要 Windows SDK 的 signtool。Windows 建置會下載並驗證 Microsoft 的 WebView2 安裝工具，目標電腦缺執行環境時會連網補裝。
- 每個平台在自己的建置機產出對應架構。把同版本成品集中後執行 `python3 -I scripts/native/release.py <更新來源HTTPS網址> <類型>:<架構>:<檔案> ...`，可加 `--notes-zh` 和 `--notes-en` 指向發行說明。類型有 `macos-pkg`、`windows-setup`、`linux-deb`、`linux-desktop-deb`、`linux-rpm`、`linux-desktop-rpm`，單檔用 `linux`、`windows`、`macos`。架構用 `aarch64` 或 `x86_64`。
- 工具讀取本機既有的發行私鑰，驗證與程式內的公鑰相符。輸出在 `target/native/feed-版本/`。先發佈版本資料夾，再發布清單和簽章。工具不會自行上傳。

<a id="agent"></a>
## 給安裝助手（Agent）

在 repo 根目錄執行。先辨識本機，再預演，確認使用者需要哪種安裝。

```sh
sh install.sh --print
sh install.sh app --dry-run
```

讀取 JSON 的 `os`、`arch`、`missing` 和 `recommended`。依使用者授權選 **一種** 模式。

| 目的 | 指令 |
| --- | --- |
| 這台當主機，含桌面程式 | `sh install.sh app --yes` |
| 只補齊依賴 | `sh install.sh needs --yes` |
| 這台連到現有主機 | `sh install.sh hands <主機位址> <配對碼> --yes`，用主機顯示的實際值替換兩個佔位符 |

安裝可能需要系統管理員權限。配對碼和金鑰不要寫進版本庫或報告。主機安裝後開啟 AnyBot 確認能看到設定或登入頁，手腳則到主機的機器清單確認已上線。`--print` 只檢查環境，不能證明服務已啟動。

<a id="flow"></a>
## 給工程師，一則訊息怎麼變成行動？

```mermaid
flowchart TD
  UI[聊天畫面] -->|HTTP| API[server 驗證與路由]
  API --> DB[(store 寫入 SQLite 事件)]
  DB --> A[agent 組合對話、記憶、技能與工具]
  A --> P[provider 呼叫模型]
  P -->|要求工具| G{gate 檢查權限}
  G -->|需核准| U[使用者確認]
  U -->|核准| T[工具執行]
  G -->|允許| T
  T -->|工具結果| A
  P -->|回覆| DB
  DB -->|SSE| UI
```

1. **接收訊息**。從 [ChatView](web/src/features/chat/ChatView.tsx) 追到 [HTTP 路由](crates/server/src/api.rs)。[store](crates/store/src) 負責 SQL，用單一寫入者記錄事件。
2. **決定下一步**。[prompt.rs](crates/agent/src/prompt.rs) 準備模型上下文，[一輪對話的狀態機](crates/agent/src/turn/machine.rs) 處理串流、工具結果、插話與停止。[provider](crates/provider/src) 隔離不同模型協定。
3. **執行與核准**。[gate](crates/gate/src) 判斷允許、拒絕或等待核准。需要憑證的工具會在動手前驗證。讀檔、操作瀏覽器和跑指令分別由專門的模組執行，結果回到對話迴圈。
4. **更新畫面**。[事件串流](web/src/lib/eventStream.ts) 更新前端。[Markdown](web/src/ui/markdown/Markdown.tsx) 處理回覆裡的圖表和 widget，[UiSurfaceView](web/src/ui/UiSurfaceView.tsx) 顯示結構化的互動元件。要查跨模組約束，見[架構說明](docs/ARCHITECTURE.md)和[系統不變量](docs/INVARIANTS.md)。

<a id="dev"></a>
## 開發與測試

需要 Rust（版本釘在 `rust-toolchain.toml`）和 Node.js／npm。

| 指令 | 做什麼 |
|---|---|
| `make hooks` | clone 後跑一次，裝 commit 前的檢查（每次 commit 自動跑 `make check-fast`） |
| `make run` | 建網頁，用 `target/dev-data` 當資料夾起伺服器 |
| `make check-fast` | commit 前的全部檢查（格式、clippy、測試、網頁型別和測試、依賴方向…），要在 2 分鐘內 |
| `make check` | check-fast 再加文件連結、doctest、沒用到的依賴；交票前跑 |
| `make e2e` | 端對端（Playwright，自己起暫時的伺服器）；截圖在 `target/screens/` |
| `make install`（`make uninstall` 移除） | 一次裝好（就是 `sh install.sh app`）：缺什麼自己補（Rust 只裝給你、Node.js 和 Linux 的 WebKit/GTK 用套件管理員，只問一次密碼），建好主機和桌面視窗。Linux：App 選單出現「AnyBot」、主機在背景跑（登入就啟動）、`anybot` 指令；Mac：「AnyBot」放進應用程式。Windows 用 `install.ps1` |
| `make desktop` | 建桌面版（Mac 出 `AnyBot.app`，Linux 出 `anybot-desktop`），主機程式 `anybot-host` 放在旁邊：這台沒有 AnyBot 在跑就自己啟動，不用連別台；在 `target/desktop/release/` |
| `make stop` | 停掉這個 repo 的 `target/` 底下跑起來的程式 |

裝到一台電腦：`sh install.sh`（`app` 自己用、`hands <主機> <配對碼>` 當手腳、`needs` 只補需要的東西、`--print` 看這台的 JSON、`--dry-run` 只看不做；`--bin 執行檔` 或 `--from 發行網址`（讀和自動更新同一份 `latest.json`，核對 SHA-256））；需要的東西清單在 `crates/core/src/needs.rs`，改了跑 `make gen-types` 更新 `install.sh` 裡那一段。

平行開發用 `scripts/worktree.sh <名稱>` 開一個獨立的工作樹（見 `docs/SUPERVISOR.md`）。

## 資料夾地圖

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
desktop/         桌面殼（Tauri，自己的 cargo workspace）：原生視窗打開主機網站，這台沒有 AnyBot 在跑就啟動旁邊的 `anybot-host`；`make desktop`
scripts/         檢查、e2e、停止、worktree、Leantime 的腳本
docs/            給 agent 看的規範和架構說明
```

## 規則在哪裡

- `AGENTS.md`：開發規範的唯一來源（關卡、寫法、資料夾結構、commit 格式）。
- `docs/SUPERVISOR.md`：監督者的工作流程。
- `docs/ARCHITECTURE.md`：crate 怎麼接、一個請求怎麼走、事件表和串流。
