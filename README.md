# AnyBot2

AnyBot 的新版：一個執行檔（`anybot`），在自己的電腦上跑，用網頁跟你的 Bot 聊天。
Bot 可以呼叫不同的模型服務、讀寫檔案、跑指令，每一步都先經過權限閘，所有事情都記在一張 SQLite 事件表裡。

## 怎麼跑

需要 Rust（版本釘在 `rust-toolchain.toml`）和 Node.js／npm。
Linux 另外要裝 D-Bus 的開發檔和 pkg-config（`store` 用 `keyring` 碰系統 keyring，會用到 `libdbus-sys`；沒裝的話建置會停在找不到 `dbus-1.pc`）：Ubuntu／Debian 是 `sudo apt install libdbus-1-dev pkg-config`，Fedora 是 `sudo dnf install dbus-devel pkgconf-pkg-config`。

| 指令 | 做什麼 |
|---|---|
| `make hooks` | clone 後跑一次，裝 commit 前的檢查（每次 commit 自動跑 `make check-fast`） |
| `make run` | 建網頁，用 `target/dev-data` 當資料夾起伺服器 |
| `make check-fast` | commit 前的全部檢查（格式、clippy、測試、網頁型別和測試、依賴方向…），要在 2 分鐘內 |
| `make check` | check-fast 再加文件連結、doctest、沒用到的依賴；交票前跑 |
| `make e2e` | 端對端（Playwright，自己起暫時的伺服器）；截圖在 `target/screens/` |
| `make install`（`make uninstall` 移除） | Linux 一次裝好：App 選單出現「AnyBot 2」，主機在背景跑（登入就啟動），點圖示直接打開 |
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
