# AnyBot2 架構

給新加入的人看的地圖：東西放在哪、一個請求怎麼走、資料怎麼流。規則（關卡、寫法）在 `AGENTS.md`。
**新增 crate、改依賴方向、加一個子系統時，要在同一次 commit 改這份**（`AGENTS.md` 第九節「結構規範」第 4 條）。

## 一、crate 和依賴方向

箭頭是「依賴」，只能往下。`agent`、`gate`、`files`、`browser`、`screen`、`stream`、`memory`、`sandbox`、`skills`、`machine`、`flows`、`mcp` 彼此不依賴，由 `server` 接起來；`store` 和 `provider` 互不依賴；`update`（更新）不依賴任何 crate，`server` 用它，`screen`、`stream`、`browser` 用它的 `Stage`／`fetch_pinned` 下載核對釘好的螢幕底層、Cisco 編碼器和 Chromium（同一套，不各寫一份）。`embed`（內建嵌入模型）用 `tools` 和 `update` 的 `fetch_pinned`，只有 `server` 用它。
這張圖由 `scripts/deps-allowed.json` 擋住（`make check-fast` 裡的 `scripts/check-deps.mjs`）。

```mermaid
flowchart TD
  app --> server
  server --> agent
  server --> gate
  server --> files
  server --> memory
  server --> sandbox
  server --> browser
  server --> skills
  server --> screen
  server --> stream
  server --> machine
  server --> flows
  server --> mcp
  server --> update
  screen --> update
  stream --> update
  server --> embed
  embed --> tools
  embed --> update
  server --> provider
  agent --> tools
  agent --> provider
  gate --> tools
  files --> tools
  browser --> tools
  browser --> update
  memory --> tools
  sandbox --> tools
  skills --> tools
  screen --> tools
  stream --> tools
  machine --> tools
  flows --> tools
  mcp --> tools
  tools --> store
  store --> core
  provider --> core
  tools --> core
```

（`server`、`agent`、`gate`、`files`、`browser`、`screen`、`stream`、`memory`、`sandbox`、`skills`、`machine`、`flows`、`mcp` 也直接用 `store` 和 `core`，圖裡省略。）

## 二、每個 crate 管什麼

| crate | 管什麼 | 入口 |
|---|---|---|
| `core` | 型別、設定清單、權限模式、沙盒規則、顯示用文字目錄（`catalog/`）。不做 IO，不依賴別人 | `crates/core/src/lib.rs`、`settings.rs` |
| `store` | 唯一碰 SQL 的地方：事件表、設定、帳號、Bot、討論串、金鑰、權限規則。`migrations/` 一版一檔只往前；`db/` 開檔、遷移、唯一寫入者 | `crates/store/src/lib.rs`、`events.rs`、`db/writer.rs` |
| `tools` | 工具之間的介面：`Tool`、`Gate`、`ToolContext`、`Toolbox`、`Permit`、`Sandbox`／`Hide`／`Closed`、`Wraps`（包在別的工具外面的工具：`Tool` 的方法只在 `wraps.rs` 轉交一次，`scripts/check-tool-wrappers.mjs` 擋漏掉的）、`internal_ip`（browser 和 skills 連外前擋內部位址）、`PromptContext`（其他 crate 填進提示詞的技能清單和記憶）、`Curator`（agent 在一輪結束、摘要前通知記憶的背景整理）和 `ModelAsk`（問 Bot 自己的模型一句話，agent 的 `GatewayAsk` 實作）；每個 Bot 都有的內建工具：`now`、`wait`、`work_notes`（工作筆記）、`ask_user`（問題卡，回答經 `Toolbox::questions` 交回，`/api/threads/{id}/decide` 的 `answer`） | `crates/tools/src/lib.rs` |
| `sandbox` | 指令沙盒：Linux 用 Landlock（關在專案裡時再加 seccomp 擋網路），macOS 用 sandbox-exec；`anybot` 自己當 launcher | `crates/sandbox/src/lib.rs`、`launch.rs` |
| `gate` | 權限閘：規則判斷（擋＞問＞允許）、核准卡、permit 簽章 | `crates/gate/src/lib.rs`（`PermissionGate`） |
| `files` | 檔案和指令工具：read／edit／list／search／shell／terminal／send_file | `crates/files/src/lib.rs` |
| `browser` | 瀏覽器工具：`browser`（17 種動作）和 `web_fetch`；自己寫的最小 CDP 用戶端（`cdp.rs`）、找瀏覽器（`find.rs`；找不到就問要不要下載釘好的 Chromium，`provide.rs`、`chrome.rs`，放 `<data>/browsers/`）、啟動關閉（`launch.rs`、`instance.rs`）；對外連線只有這台機器上的瀏覽器和公開網頁 | `crates/browser/src/lib.rs` |
| `stream` | 螢幕即時畫面（#518）：`yuv.rs`（桌面給的像素直接轉 I420，順便縮到 ≤1920 寬，分幾條執行緒；用平均不用最近點）、`rate.rs`（六級：每秒幾 bit、多寬、每秒幾張；`Line` 照一條線的延遲和掉包升降級）、`encoder.rs`（Cisco openh264 用 `openh264` crate 的 libloading 載入，載入時 crate 會核對 Cisco 公佈的 sha256，我們自己沒有 unsafe；`Fixed` 是測試用的固定畫面）、`provision.rs`（釘 2.7.0，從 Cisco 的 `ciscobinary.openh264.org` 下載 `.bz2` 一次放 `<資料夾>/tools/openh264-2.7.0/`，壓縮檔和解開後各核對 sha256）、`feed.rs`（抓畫面→編碼→`Out`，每秒最多 60 張，桌面說得出有沒有畫就等它變了才抓；沒變不送、每秒補一張、抓不到就不送、編碼器漏掉的馬上補、有人要 key 就重送；用大家要的裡面最低的那一級）、`streams.rs`（一個畫面一個 `Producer`，自己結束就再開，最後一個觀看者走了就停）、`pace.rs`（走 WebSocket 時，慢的線少送幾張）、`session.rs`（str0m：瀏覽器的 offer→answer，UDP 埠 7810～7899，一個觀看者一個，PLI 變成要 key 的旗標；playout-delay 0，叫瀏覽器一到就畫）。不知道螢幕、機器、HTTP：畫面和位址由 server／手腳交給它 | `crates/stream/src/lib.rs` |
| `screen` | 螢幕操作（#126）：`computer` 工具（`tool.rs`、`act.rs`、`batch.rs`）、每個 Bot 一份的元件編號和「哪裡變了」（`table.rs`）、遮蔽卡號和驗證碼（`redact.rs`）、畫面像素和 PNG（`frame.rs`）；底層藏在 `Backend`（`backend.rs`）後面，`test_support.rs` 是 CI 用的假螢幕。每個動作先問權限閘（帶程式名稱、視窗標題、按鈕上的字）再送給底層；底層由 `provision.rs` 找（安裝檔旁的或下載到 `<資料夾>/tools/`，釘版本、核對 sha256，不用 sudo），`prepared.rs` 沒準備好就說原因。底層是 cua-driver 0.53.0（Linux／Mac 是 tar.gz、Windows 是 zip，解開放在 `tools/0.53.0/<檔名>.d/`，核對的是壓縮檔的 sha256）。**cua-driver 自己固定把設定和快取放在 `~/.cua-driver`（0.53.0 的環境變數改不掉）**：AnyBot 啟動它時先執行 `telemetry disable`；移除 AnyBot 時使用者可以刪掉那個資料夾，裡面沒有 AnyBot 的資料。對外連線只有下載底層一次。即時畫面用的 `live.rs`（把網頁的點擊和按鍵換成動作）和 `Backend::live()` 也在這裡；`live()` 在 Linux／Mac 用快速的看（`shoot.rs` 的 `Shoot`：wlroots 用 `wlr_shot.rs` 的 screencopy、X11 用 GetImage、Mac 用 `mac_shot.rs` 的 ScreenCaptureKit、GNOME／KDE 用 `portal/pictures.rs` 讀 portal 的影像串流，靠系統的 `gst-launch-1.0`），沒有才退回 cua 的截圖（GNOME／KDE 最少隔 2 秒一張，INV-live-12）。**按的人是我們自己**（`input.rs` 的 `Input`）：Linux 用 wlroots 虛擬裝置或 XTest，GNOME／KDE 用系統的 RemoteDesktop portal（`portal.rs`，ashpd 走 D-Bus，自己一條執行緒；第一次桌面會跳出「允許遠端控制」，記住的 token 放在底層旁邊的 `portal-restore-token`），Mac 用 Quartz 事件（`mac_input.rs`、按鍵表 `mac_keys.rs`），等於真的滑鼠和鍵盤，Dock、選單列、桌面、拖曳都按得到；只有 Windows 由 cua 自己按。cua 在 Mac 和 Linux 只負責看（截圖、元件、視窗）。Bot 在使用者的瀏覽器開的網頁放在它自己的視窗，一輪結束關掉（`pages.rs`、`pages/`，INV-screen-11） | `crates/screen/src/lib.rs` |
| `machine` | 多機（#124）：機器和能力（`caps.rs`）、手腳和主機之間的訊息（`proto.rs`）、配對與 TLS 指紋、心跳、重連、遠端執行器、`use_machine`；`anybot join` 用同一個執行檔當手腳。手腳上的工具可以問主機的權限閘（`Ask`／`Answer`，螢幕工具用它帶程式名稱和按鈕字），主機可以叫手腳重新檢查能力（`Recheck`，螢幕底層下載重試）。主機在手腳每次連上和刪 Bot 時告訴它現在有哪些 Bot（`Bots{alive}`），手腳刪掉其他 Bot 的瀏覽器設定檔（離線的手腳下次連上就刪，不用另外記）。一輪結束時主機送 `TurnEnded`（`server/src/turn_ends.rs`），手腳轉告每個工具（`Tool::turn_ended`），瀏覽器分頁和 Bot 開的視窗就在那台關掉；舊版手腳不認得就略過。對外連線只有手腳連主機（WebSocket over TLS，只認配對時記下的憑證）；SQL 在 `store/src/machines.rs` | `crates/machine/src/lib.rs` |
| `mcp` | 外接 MCP 伺服器（MCP 用戶端，#pmcp）：用官方 SDK `rmcp` 3.12.1（只開 client、子行程 stdio、streamable HTTP；釘死版本是因為協定還在動，不自己寫是因為 SSE、重連、版本協商都已經有現成的）。`Mcp`（`manager.rs`）每個伺服器一個 `Slot`（`slot.rs`）：第一次有 Bot 要用才連、斷了或失敗後隔 2 秒起、每次加倍到 60 秒再試、`notifications/tools/list_changed` 之後下次用到重讀 `tools/list`；設定一變就換新的 Slot。stdio 伺服器用設定的指令、參數、環境變數直接啟動（不經 shell；環境變數在主機的之外再加設定的）。設定裡的值可以是 `{"secret": 編號}`，連線時才經 `Secrets`（server 用金鑰庫實作）打開。每個工具變成 `mcp__<伺服器>__<工具>`（`name.rs`：只留 `[a-zA-Z0-9_-]`、最長 64、改過名的加雜湊尾巴、伺服器那段不含連續兩個底線），`readOnlyHint` 為真的 `kind()` 是 `read`、其他是 `run`，包在權限閘的 `guarded` 後面；結果 `output.rs`：文字照留、第一張圖像截圖一樣存成對話的檔案、resource 變短文字、structuredContent 在沒有文字時變 JSON、isError 變錯誤。是 tools 的 `ToolSource`，`Toolbox::offered` 把有連到這隻 Bot 的、啟用中的伺服器的工具加進去（外接 Agent 的 AnyBot 橋本來就列 offered 的工具，自動拿得到）。權限閘：agent 對 `readOnlyHint` 的 MCP 工具把類別換成 `mcp_read`（`tools/source.rs` 的 `gate_category`），閘對沒有規則的這種呼叫放行（擋和問的規則仍然算）；其他 MCP 工具照一般「沒有規則就問」，核准卡的「一律允許」草擬 `mcp call <伺服器>/<工具>`。SQL 在 `store/src/mcp.rs`（遷移 0070）；HTTP 在 `server/src/api/mcp.rs`（`mcp/check.rs` 檢查請求）；匯入舊資料時舊的 MCP 連線也變成這裡的列（`server/src/import/mcp_rows.rs`，不連到任何 Bot，撤銷時一起刪）；金鑰庫經 `server/src/mcp_vault.rs` 交給 `Secrets`。**登入**（OAuth 2.1＋PKCE，用 rmcp 的 `auth`）：`sign_in.rs` 的 `SignIns` 開始和收回一次登入（`POST /api/mcp/sign-in`→服務的登入頁→`GET /oauth/callback`，回來的位址一律是 `http://localhost:<埠>`，AnyBot 在別台時把網址貼回 `POST /api/mcp/sign-in/back`），憑證存在金鑰庫（`mcp_servers.sign_in_secret`，遷移 0088），連線時由 `Keeper` 讀出、到期自己續期。`bin/fake_mcp_server.rs` 是測試用的假伺服器（`fake_mcp_app.html` 是它的計數器畫面）。**MCP Apps**（`io.modelcontextprotocol/ui`，見下面「MCP 畫面」）：`initialize` 宣告 `extensions`；`app.rs` 讀工具的 `_meta.ui`、組 `mcp_app` 明細，`slot/screen.rs` 讀畫面、給畫面叫工具。對外連線：本機子行程、使用者填的網址 | `crates/mcp/src/lib.rs` |
| `flows` | 工作流（wiki 18，#128）：圖的型別和規則（`graph.rs`：卡片、連線、註解；連線不連自己、不重複、不連回觸發、不繞圈；`graph/order.rs`：觸發到得了的卡、只看連線的拓撲順序＝第 k 步）、執行引擎（分支同時跑、匯合、條件、等你確認、排隊、停止、中斷後接著跑）。Bot 做事和問模型透過 `Hands` 介面，由 server 用 `Agent` 實作（一般的 `send_with`＋等這一輪結束，沒有第二個迴圈）。執行只寫事件（`flow.run`／`flow.step`），`store/src/flows/runs.rs` 在寫入時算出 `flow_runs`／`flow_steps`。`server/src/flow_hands.rs` 是 `Hands` 的實作（Bot 卡＝那個 Bot 新開一段對話的一輪、等 `Agent::turn_end`；模型卡＝`GatewayAsk::ask_model`），HTTP 在 `server/src/api/flows.rs`（工作流、版本）和 `flow_runs.rs`（執行、執行紀錄、停止、繼續、接著跑、試跑）；伺服器啟動時 `Flows::boot` 把被中斷的執行標「中斷」。定時（wiki 17，#130）：`schedule.rs` 時間規則（純計算，照舊版 `routines.rs`），`timer.rs` 定時器（時鐘從外面給；背景工作表 `jobs` 記下一次、連續失敗、暫停；到點用同一個引擎 `Flows::run(By::Schedule)`；電腦睡著或 AnyBot 沒開而過了的時間，醒來只跑一次一般的排程，不分遲到或錯過；暫停寫 `flow.schedule`；不是工作流的背景工作用 `timer/other.rs` 的 `OtherJob` 掛在同一個定時器和 `jobs` 表，例如每天的備份），server 開機時在 `Flows::boot` 之後起定時器；`server/src/api/flow_schedule.rs` 是暫停／繼續和「下一次」（`GET /api/flows/{id}` 的 `schedule`），盯網頁（觸發 `watch`）用同一個定時器和 `jobs`：`timer/watch.rs` 看一次（`Hands::read_page`，server 用 `browser` 的 `WebFetch::look`，不開瀏覽器、不帶登入），`watching.rs` 比對（純計算），上次的樣子在 `store/src/flows/watches.rs` 的 `flow_watches`，有變化才 `Flows::run(By::Watch)`；HTTP 在 `server/src/api/flow_watch.rs`；排程開的對話標題「〔排程〕名稱 日期」在 `flow_hands.rs`。Bot 用的 `workflow` 工具（#132）在 `tool.rs`（`tool/edit.rs` 加步驟、改、刪、連線、便利貼；`tool/layout.rs` Bot 的卡排成一列、手擺過的不重排；給模型的字在 `tool_words.rs`）：存檔走同一張 `flows` 表，改之前留一版（reason＝bot），寫的 `flow.changed` 帶 Bot、對話和改到的卡片（`touched`），畫布旁邊的聊天靠它跳過去、亮卡片；引擎在 Agent 之後才做好，server 用 `WorkflowTool::bind` 交給它。SQL 在 `store/src/flows.rs`、`store/src/jobs.rs` | `crates/flows/src/lib.rs` |
| `update` | 更新（wiki 16 FR-set-26、27，#138）：發行清單 `latest.json`＋`latest.json.sig`（Ed25519，公鑰編進程式 `keys.rs`；debug 建置另外信任公開的測試金鑰）、版本比較、從「更新來源」下載並邊下載邊核對 sha256（`Stage`：手腳從主機收檔也用它）、驗過才跑一次 `anybot __anybot_version`、換掉執行檔（舊的留 `updates/before/`）、`updates/pending.json`／`failed.json` 標記；`sign-release` 做清單和金鑰。主機那一側在 `server/src/update.rs`（檢查、每天的 `OtherJob`、安裝：#135 的備份→換檔→#134 的重新啟動；新版起不來 app 呼叫 `back_out` 換回舊的）。手腳跟著更新（FR-set-27）：`POST /api/machines/update` → `Hub::want_update` 斷開那台 → 它重新打招呼時 hub 回 `Msg::Update`（清單＋簽章）並用二進位幀（`UPDATE_BYTES`）傳那台系統的程式（`server/src/update/hands.rs` 的 `HandSource` 從自己版本的清單取檔）→ 手腳的 `HandUpdate` 自己驗簽章、sha256、試跑再換（Mac 重放 `AnyBot Hand.app` 並簽名）→ `anybot join --data` 同一個 PID 重新執行。在版本比對之前做，所以協定不相容的手腳也更新得了。安裝器（#467）用同一份清單格式。只連使用者設定的更新來源 | `crates/update/src/lib.rs` |
| `embed` | 記憶的內建嵌入模型（FR-mem-10，試做 #66）：bge-small-zh-v1.5（fp32 ONNX，95MB），第一次用到時從 Hugging Face 的釘死版本下載、用 `update::fetch_pinned`（和自動更新、螢幕底層同一套邊下載邊核對 sha256）放進 `<資料>/models/<名稱>/`，再用 tract（純 Rust 的 ONNX 執行器）和 tokenizers 在本機跑。實作 tools 的 `Embedder` 介面（`model`、`state`、`prepare`、`embed`），server 交給 memory；也可以在記憶頁換成遠端的模型（區網 Ollama 或 OpenAI 相容 embeddings）：連線在 `provider` 的 `RemoteEmbed`（逾時、32 筆一批、錯誤用代碼），位址和金鑰借用「模型」頁已存的服務（金鑰仍在金鑰庫），來源／服務／模型名稱三個設定 `memory.embed.*`，`server/src/memory_embed.rs` 把它接成 `Embedder`；換模型時 `Semantic::set_embedder` 丟掉記憶體裡的舊向量（只用文字找，絕不混用不同模型的向量），背景把每段重做（`chunk_vectors.model` 記哪個模型做的），進度走 meaning 狀態 | `crates/embed/src/lib.rs` |
| `memory` | 記憶（#122）：帶給模型（`context.rs`：每則訊息最多找 5 段，用 `memory.carried` 事件固定，模型還看得到的段落不再帶一次；`relevant.rs`：只帶真的和訊息有關的段落；`always.rs`：釘選和關於你每輪放系統提示，合計最多 2,000 token，放不下的只列標題、改用搜尋找）、筆記切段（`chunk.rs`）、全文索引用的字（`text.rs`：OpenCC 轉繁體、中文兩字一組）、寫筆記和版本（`notes.rs`）、搜尋（`search.rs`：全文前 30 段＋意思前 30 段用 RRF 合併，意思那份照相似度打折）、意思搜尋（`semantic.rs`，#137：`Semantic` 在背景用 `Embedder` 替沒有向量的段落做向量、存 `chunk_vectors`、記憶體裡一份 int8 快取；有筆記才第一次下載模型，好之前只用文字；`similar.rs` 每篇最像的 5 篇存 `note_similar`，只重算段落變了的那篇和它進出名單的那幾篇）、記憶地圖 `GET /api/memory/map`、測試台 `POST /api/memory/probe`（`server/src/api/memory_map.rs`、`memory_probe.rs`）、`recall`／`remember`／`update_note`／`forget` 四個工具、背景整理和每日日誌（`curate.rs`：一輪結束閒置 2 分鐘或摘要前，用 `ModelAsk` 讀新對話、寫筆記、發 `memory.noted` 事件；閒置時只有幾個字的新對話先不讀，留到下次一起讀；用量記成沒有 `thread_id` 的 `model.call`；進度記在 `memory_cursors`）；SQL 在 `store/src/memory.rs` | `crates/memory/src/lib.rs` |
| `skills` | 技能（wiki 91）：技能庫（正本在資料庫，`skills-cache/<編號>/` 只當 cache，用雜湊檢查）、內建 8 個（編進執行檔，第一次啟動放進技能庫）、`use_skill` 工具、參數替換、檔案格式與上限檢查（`pack`）、提示詞第 ③ 段的技能清單（`SkillsContext` 實作 `tools` 的 `PromptContext`）、所有安裝入口共用的「待安裝」和確認卡（`pending`：先檢查、先存成待安裝，按「安裝」才進技能庫，同名時附版本和差異 `diff`）、上傳 zip／資料夾（`upload`）、GitHub 資料夾和單一網址安裝（`github`，只用 `remote` 對外連線：不連本機和內部網路、每次轉址重查、最多等 20 秒）、市集清單與「已加入／有更新」（`market`，清單在資料庫 `skill_market`）、做完一件事後回頭看（`learn::Learner`，掛在一輪結束的 `Curators`：五步以上會動手的工具、做完的一輪，用 Bot 自己的模型把成功的做法寫成技能，檢查完直接裝進技能庫（來源 bot，不要確認卡；外來技能照舊要），同名就是 Bot 自己那個技能的新版本，使用者帶來的技能不覆蓋；聊天邊註「學會了」可以「不要這個」） | `crates/skills/src/lib.rs` |
| `provider` | 模型服務：OpenAI、Anthropic、外接 Agent（ACP）；一種請求、一串事件；外接 Agent 在對話裡的工作位置是那段對話的工作資料夾（專案資料夾，沒有就是那個 Bot 的）（`Request::cwd`，`turn/call.rs` 填；改了就重開會話；INV-acp-2），沒有對話的試連、一次性、背景請求才用 `<資料>/agents/<名>`；`bin/fake_acp_agent.rs` 是測試用的假 Agent | `crates/provider/src/lib.rs` |
| `agent` | 對話引擎：討論串投影、組 prompt、跑一輪（串流、停止、後備模型、插話、群組） | `crates/agent/src/agent.rs`、`turn.rs` |
| `server` | HTTP：JSON API（一個資源一個檔，路由集中在 `api.rs`）、SSE、登入、HTTPS、內嵌網頁（文字資產由 `web/scripts/compress.mjs` 預先壓成 br／gz、不留原檔，`static_files.rs` 依 Accept-Encoding 送）、Web Push 推播（`push/send.rs`，唯一對外連線）；把以上模組接起來 | `crates/server/src/api.rs`、`state.rs` |
| `app` | 執行檔：只負責參數、開資料夾、起伺服器；「重新啟動」（`POST /api/system/restart`→`server/src/runtime.rs` 的 `Run`）讓伺服器照常收尾，app 放掉資料夾鎖後用同樣的參數 exec 自己（`app/src/restart.rs`，同一個 PID）。備份和還原（wiki 16 FR-set-22～24，#135）：`store/src/backup.rs` 用唯讀連線 `VACUUM INTO` 做快照、用 zstd 壓成一個 `.db.zst`（`backup/packed.rs`：檔頭是 zstd 會跳過的一個小框，寫時間和用到的檔名，列表和清理不必解壓）、`files/` 的檔案依內容雜湊只存一份在備份資料夾旁的 `files/`（`backup/pool.rs`，清理時刪掉沒有備份用到的）、留 7 天＋4 週，舊的未壓縮 `.db`（檔案嵌在表裡）照樣能列出、清理、還原；下載會轉成一個完整的 .db（`export_portable`）；`backup/restore.rs` 檢查、預備到 `資料夾/restore/`（寫完才放 `ready`），下次 `Db::open` 先換上；`server/src/backup.rs` 是檔名、資料夾、改存預設和每天的 `OtherJob`，HTTP 在 `api/storage/backups.rs`，「立即備份」和診斷的檢查資料庫都先回 202，在背後做，網頁再問做完沒（`server/src/chores.rs`）；還原走同一個「重新啟動」 | `crates/app/src/main.rs` |
| `web/` | 網頁：`lib/`（api、事件串流）、`ui/`（共用元件）、`features/<功能>/` | `web/src/lib/api.ts`、`eventStream.ts` |
| `desktop/` | 桌面殼（M6-6，Tauri 2）：**自己一個 cargo workspace，不依賴 `crates/`**，主 workspace 也不依賴它。一個原生視窗打開主機網站；殼自己只有 `anybot://localhost/` 一頁（`setup.rs`，Rust 直接排版、沒有 JS）：第一次輸入主機位址 → `probe.rs` 試連（手動跟著 http→https 轉址，問 `/api/auth/state`）→ 是 AnyBot 才記在設定資料夾的 `host.json`；之後每次開先試連記住的主機。主機開了 https 而這台還沒信任 AnyBot 根憑證（#246）：`trust.rs` 經 http 抓 `/anybot-root.cer`、算指紋（跟主機「連線」卡比對）、存在設定資料夾，小頁說怎麼信任（Mac：「打開根憑證」進鑰匙圈；Linux：`sudo trust anchor` 一行）——信任放在系統層，因為 Mac 的 WKWebView 不讓 App 自己加根憑證。常駐（`tray.rs`）：關視窗只是藏起來（才收得到通知）、系統匣選單（打開、換主機…、結束）、Mac 點 Dock 圖示叫回視窗、全域快捷鍵 ⌘/Ctrl+Shift+Space、只跑一份（再開一次＝叫出視窗；Wayland 不給 App 搶全域鍵，就在視窗管理員綁一個鍵執行 `anybot-desktop`）。原生通知（`notify.rs`）：不另做一套判斷——伺服器原本決定推播的 `push::notify` 也寫一筆 `push.notice` 事件；殼在主機頁面放 `window.anybotShell`（初始化腳本），網頁 `lib/shell.ts` 從事件串流收到 `push.notice`、不是正在看的那段對話就呼叫殼的 `notify` 指令（只對主機的網址開放這一個指令，打開主機時用 `CapabilityBuilder` 加上），殼用 notify-rust 跳系統通知（Linux D-Bus、Mac 通知中心），點了叫出視窗並把網頁帶到那段對話。網頁上連到別的網站的連結用使用者的瀏覽器打開（`links.rs`）。字在 `catalog/` | `desktop/src/app.rs`、`setup.rs` |

**網頁的型別從 Rust 產生**（不手寫第二份）：`make gen-types`（`crates/app/src/bin/gen_types.rs`）寫出 `web/src/lib/generated/events.ts`（每種事件的 body，從 `core` 的事件登記表）和 `api.ts`（聊天 API：`MessagesPage`、`ChatItem`…，從 `agent` 的 struct 用 `ts-rs` derive）；`web/src/lib/chatTypes.ts` 從這裡轉出。改了事件格式或這些 struct 沒重產，`crates/app/tests/generated_types.rs` 會失敗。伺服器用 `json!` 組的回應（Bot、Provider、設定…）還是手寫在 `web/src/lib/api/`。

接線在 `crates/server/src/state.rs`：建出 `PermissionGate`、沙盒、`Files`，用 `Toolbox::with_sandbox(..).with_gate(..).with_tools(files.tools())` 組好交給 `Agent`；模型服務由 `server/src/gateway.rs` 的 `SavedServices` 實作 `agent` 的 `Gateway`。紀錄檔：`server/src/logs.rs` 在資料夾的 `logs/` 輪替寫檔（每個 `/api` 請求一行帶 request id，`logs/trace.rs` 另外讀事件表，每個回合步驟一行帶 thread／turn／step，只有代號和工具名），「資料放在哪」那張卡下載。

## 三、一個請求從網頁到模型再回來

以「使用者送出一則訊息」為例：

1. **網頁**：`web/src/features/chat/useChat.ts` 呼叫 `web/src/lib/api/threads.ts` 的 `sendMessage`，`POST /api/threads/{id}/messages`（帶 `client_id`，重送不會重複）。
2. **伺服器**：`crates/server/src/api/threads.rs` 的 `send` 檢查長度、登入，呼叫 `Agent::send`。路由先過 `auth::guard`（`api.rs`）。
3. **agent 收訊息**：`crates/agent/src/interject.rs` 的 `send_with`。如果這個討論串已經有一輪在跑，就寫一筆 `interject.queued`（排隊或「立刻插話」）；沒有就寫 `chat.user` 事件，然後 `start` 起一個 runner。
4. **runner**：`crates/agent/src/runner.rs` 的 `run_thread`：一輪接一輪跑到沒有訊息在排隊（群組走 `group.rs`，輪流發言）。
5. **一輪**：`crates/agent/src/turn.rs` 和 `turn/`（`start.rs` 決定誰回答、用哪些模型和工具，`record.rs` 寫這一輪自己的事件）。`prompt.rs` 把事件投影成給模型的訊息；`turn/machine.rs` 是步驟迴圈：每一步寫 `step.model`，呼叫模型，執行模型要的工具，把結果交回去，直到模型不再要工具，寫 `text.done` 和 `turn.ended`。
6. **呼叫模型**（提示詞快取：系統訊息整段固定不變，日期跟著第一則使用者訊息、換日時再說一次；Anthropic 的請求在系統訊息和最後一則訊息標快取點，`provider/src/anthropic/request.rs`）：`turn/call.rs` 透過 `Gateway`（server 的 `SavedServices`）呼叫 `provider`，一邊收一邊寫 `text.delta`；第一個模型失敗會換後備模型（`cooldown.rs` 讓壞掉的模型休息一陣子）。
7. **事件表**：每個事件都是 `events` 表的一列（見第五節）。**所有事情都只寫事件表**，沒有別的路。
8. **SSE**：`crates/server/src/api/events.rs` 的 `pump` 發現新事件（資料庫的 broadcast 提醒），從資料庫讀出來，用 SSE 送給每個開著的分頁。
9. **網頁**：`web/src/lib/eventStream.ts` 維持一條 `EventSource`；`features/chat/chatEvents.ts` 的 `applyEvent` 把事件套進畫面狀態（文字一邊長出來、工具卡、核准卡）。

## 四、一次工具呼叫怎麼走

模型說要用工具（例如 `shell`、`read_file`）：

1. `crates/agent/src/turn/batch.rs` 的 `run_tools`：同一步的呼叫照順序一個一個過閘（核准卡一次一張），過了就立刻開始跑，跟其他呼叫並行；參數裡 `path` 一樣的呼叫照順序排隊；有一個被拒絕，同一步後面的都回「取消」。每個呼叫在 `turn/exec.rs`：`admit` 寫 `tool.call`（名稱、參數）並問閘，`execute` 執行。
2. **閘**：組出 `GateCall`，呼叫 `Gate::check`（介面在 `tools`，實作是 `gate` 的 `PermissionGate`）。閘依這個 Bot 的權限模式和資料庫裡的規則判斷：擋（`Verdict::Deny`，模型會收到原因）、問（寫 `gate.asked`，聊天出現核准卡，等使用者回答；使用者按停止就中止）、或允許。
3. **permit**：允許時閘簽一張 `Permit`（`gate/src/permit.rs`，有時效、綁這一次呼叫），放進 `ToolContext`；要把呼叫交給別台機器時，對方用簽章驗證。
4. 寫 `tool.started`，執行 `tool.run(args, ctx)`。
5. **files／sandbox**：`files` 的工具實際讀寫檔案；指令類（`shell`、`terminal`）先經 `Sandbox::wrap`（`files/src/shell.rs`），在 Linux 變成 `anybot __anybot_sandbox … -- argv`，由 `sandbox` 的 launcher 用 Landlock 關起來再執行。寫程式的對話裡，沒有規則說到的指令由 `gate/src/boxed.rs` 決定要不要不問就跑：憑證帶「只能關著跑」的標記，`Sandbox::boxed` 讓 launcher 只開專案和建置快取的寫入，再用 seccomp（`sandbox/src/no_network.rs`）擋掉所有 socket；這台做不到（Mac、Windows、舊核心）就照樣問。被擋的路徑會在輸出裡說明是哪條規則。
6. **結果**：輸出太長會截斷給模型，完整的存起來用 `read_result` 讀回。
7. 寫 `tool.finished`（結果、耗時、狀態：done／failed／denied／stopped），結果交回模型進下一步。

## 五、事件表和串流

- 表在 `crates/store/migrations/0001_events.sql`：`seq`（自動遞增，全域順序）、`at_ms`、`bot_id`、`thread_id`、`turn_id`、`step`、`kind`、`actor`、`body`（JSON 文字）、`v`（格式版本）、`client_id`（唯一，重複寫入只存一筆）。
- 寫入：`store` 只有一條寫入執行緒（`db/writer.rs`），所有寫入排隊；讀取用另一組唯讀連線。每次寫入後用 broadcast 通知有新的 `seq`。
- 常見的 `kind`：`chat.user`、`interject.queued`、`job.started`／`job.ended`（背景指令）、`loop.hint`（只給模型看的提醒）、`work.notes`（Bot 的工作筆記，摘要後原文補回）、`turn.started`、`step.model`、`model.call`、`text.delta`、`text.done`、`tool.call`／`tool.started`／`tool.progress`／`tool.finished`、`gate.asked`／`gate.answered`／`gate.decided`、`turn.ended`、`setting.changed`、`push.notice`（一則系統通知送出了；桌面殼靠它跳通知）。
- **事件格式只寫在一個地方**（NFR-act-7）：`crates/core/src/events/kinds.rs`（和 `kinds/admin.rs`）列出每一種 `kind`、body 的欄位和型別、版本號（寫進 `v`）。`NewEvent::new` 從這裡拿版本號；debug 版（測試、e2e、`make run`）的 `store` 寫入時用 `anybot_core::check_event` 檢查，種類或欄位沒登記、型別不對就拒絕；`crates/app/tests/event_kinds.rs` 再掃一次程式碼裡所有 `"家族.名稱"` 字串。新增事件或欄位要先登記，改了讀法要加版本號。
- **大型內容另存成檔**（ARCH-6、FR-act-3）：事件只留雜湊。`store/src/blobs.rs` 把內容存在資料夾的 `blobs/<前兩碼>/<sha256>`，一樣的內容只存一份。現在存的有：一步的提示詞裡 4 KiB 以上的訊息（`agent/src/prompt_blobs.rs`，事件裡變成 `{role, blob}`，系統提示詞每輪都一樣所以只存一份）、工具的完整輸出（`files/src/output.rs`，給模型的編號由雜湊算出，`read_result` 讀回）。blob 30 天沒再寫入就由伺服器每小時的清理刪掉（FR-act-6，`server/src/lib.rs`），事件還在：看完整提示詞時那一則顯示「內容已過期（保留 30 天）」，`read_result` 告訴模型已過期；「資料放在哪」的「工具輸出、完整提示詞」算的就是 `blobs/` 加舊的 `tool-output/`。沒有手動清的按鈕（12-03 決定）。使用者附的檔案也照內容雜湊存在 `files/`（跟 Bot 交的檔案一樣），舊的 `files/<亂數 id>` 照樣讀得到。
- **討論串是事件的投影**：`agent/src/projection.rs` 把事件由舊到新折成畫面上的項目（`text.delta` 累加，到 `text.done` 取代；一則 Bot 回答怎麼被事件改變在 `projection/bot.rs`，工具步驟和卡片在 `projection/steps.rs`）。聊天畫面一頁一頁讀在 `agent/pages.rs`；伺服器中途停掉留下沒結束的一輪，由 `agent/recover.rs` 收尾。沒有另外存「訊息表」。
- **專案的快照**（INV-work-3、INV-work-4）：對話有專案資料夾時，`files/src/keep.rs` 的 `Keeper` 是 `Curator`，每一輪前後各記一份，寫成 `project.kept` 事件。內容用系統的 git 存在 AnyBot 資料夾的 `project-history/`，不碰專案自己的 `.git`；不收 `.gitignore` 排除的和超過 20 MB 的檔案，留 30 天。「改動」是兩份快照的差別，退回先存現況再寫 `project.restored`，所以能復原；兩輪之間變過的檔案算使用者改的，沒點名就不動。API 在 `server/src/api/changes.rs`。
- **專案自己的 git**（INV-work-5、INV-work-6）：`files/src/repo.rs` 的 `Repo` 只在使用者按了才動手（另開一份、commit、開 PR、從 GitHub 抓專案），API 在 `server/src/api/repo.rs`。「自己的一份」是 `~/AnyBot/worktrees/` 裡的 git worktree，不記在資料庫：`tools/src/paths.rs` 的 `copied_from` 讀資料夾裡的 `.git` 檔就知道。和快照用的 git 分開。
- **分身**（INV-help-1、INV-help-2）：寫程式的對話裡，Bot 用 `ask_bot` 找自己（`agent/src/delegate/helper.rs`），在同一個專案另開一段對話做一部分的事，做完就封存。只查不改的由 `turn/plan.rs` 擋；動手的在專案的另一份改，`tools` 的 `Copies` 介面由 `server/src/copies.rs` 接到 `files/src/repo/lend.rs`（從專案現在的樣子開一份 git worktree，改動用一個 patch 整份放回來）。
- **串流不會漏、不會重**：`events.rs` 的 `pump` 永遠先從資料庫讀 `seq` 之後的事件，再等 broadcast 提醒；訂閱在讀取之前，中間寫入的事件不會被漏掉；落後的接收者也不會跳過或重複。斷線重連用 `Last-Event-ID`（或 `?since=`）從上次的 `seq` 接著送。
- 網頁開新頁面時先問 `/api/events/tail` 取得現在的最新 `seq`，載入歷史後再從那裡接串流（`eventStream.ts` 的 `started`）。

## 六、設定放哪

- **全部在資料庫，不讀環境變數、不讀設定檔**（clippy 擋 `std::env::var*`）。執行檔只收 `--data <資料夾>`。
- 設定清單只有一份：`crates/core/src/settings.rs`（每個設定的 key、範圍、預設值、說明、所在分區）。
- **主機用你終端機的 PATH 跑**：`scripts/native/anybot-run` 算出 PATH 再換成主機；Linux 套件把它放在主機旁邊，`install.sh`、桌面程式、Mac 的手腳用編在程式裡的同一份（`anybot __anybot_run`，`crates/app/src/run_here.rs`）。
- **裝好的 AnyBot 第一次啟動自己補不用密碼的東西**（`crates/server/src/needs_start.rs`，只有程式名是 `anybot-host` 時）：Node.js（`node_here.rs`，釘版本和 sha256，放 `~/AnyBot/.tools/node`；`install.sh` 用 `anybot __anybot_node` 走同一份）、沒有瀏覽器時的 Chromium、技能的 Python 套件；螢幕底層照舊由 `screen_here::warm_up` 下載。要密碼的系統套件由 `install.sh` 或 `.deb`／`.rpm` 的 `Recommends` 裝，剩下的在「這台電腦」按安裝。Windows 的 Node.js 附一個 `anybot-npx.cmd`（先把自己放進 PATH 再叫 npx），`acp/startable.rs` 優先用它。
- **需要的東西清單只有一份**（FR-set-32，#467）：`crates/core/src/needs.rs`（瀏覽器、LibreOffice、中文字型、AT-SPI、Python、技能的 Python 套件、Node.js、螢幕底層；怎麼找、每個套件管理器的套件名）。`anybot_tools::needs` 照它檢查這台（瀏覽器工具、LibreOffice 預覽找程式也走這裡）；啟動時檢查一次寫日誌，手腳把結果放進能力回報；`install.sh` 裡的清單區塊由 `make gen-types` 從它產生，過期時 `crates/app/tests/generated_types.rs` 會失敗。`install.sh --from <網址>` 讀和更新（#138）同一份 `latest.json`，挑這台的檔案、用 `sha256sum` 核對再裝。
- 值存在 `settings` 表（`crates/store/src/settings.rs`），分三層：系統、Bot（有「全部 Bot 的預設」）、裝置；讀的時候由近到遠找。每次改都寫一筆 `setting.changed` 事件。
- 修改紀錄：`setting.changed`、`bot.changed`、`bot.models_changed` 事件都帶 `before`／`after`；`store/src/history.rs` 讀出來（Bot 和系統範圍）並能還原，網頁在 Bot 設定頁和管理›系統的「修改紀錄」（`/api/history`）。
- Bot 複製、匯出、匯入（`.anybot` 檔）在 `store/src/bot_pack.rs`；所有寫入（API、還原、匯入）最後都經過 store 的檢查，`SettingDef::refused_values` 讓測試從設定清單自動產生。
- 網頁的 `管理` 頁透過 `/api/settings`（`crates/server/src/api/settings.rs`）讀寫。
- 金鑰、密碼不放設定表：`store/src/secrets.rs` 加密存在資料庫，主金鑰在系統 keyring 或資料夾裡的 `master.key`。
- 權限規則（每個 Bot 的三種模式和規則）在 `store/src/gate.rs`，由 `gate` 讀。
- 畫面文字在 `web/src/i18n/`；伺服器自己排版的文字在 `crates/core/src/catalog/`。

## 七、迴圈核心的大小（NFR-loop-7：≤ 500 行，一個明確的狀態機）

迴圈核心＝狀態機 `crates/agent/src/turn/machine.rs`（`Phase`：Prepare → Model → Tools → Review → Prepare…，Paused／End）加上它操作的一輪狀態 `crates/agent/src/turn.rs`（`Turn`）。背景指令的通知和叫醒在 `crates/agent/src/jobs.rs`（`files` 寫 `job.started`／`job.ended` 事件，`agent` 讀；手腳上的由 `crates/machine/src/progress.rs` 送回主機，送到哪裡記在手腳資料夾的 `hand-jobs.json`，INV-job-2）。其他是狀態機叫的零件，不算核心。

| 檔案 | 行數（含註解） | 程式行（不含空行、註解） | 管什麼 |
|---|---|---|---|
| `turn/machine.rs` | 253 | 198 | 狀態機本身 |
| `turn.rs` | 245 | 185 | 一輪的狀態 |
| **核心合計** | **498** | **383** | ≤ 500 ✓ |
| `turn/start.rs` | 135 | 123 | 開始一輪（含單元測試） |
| `turn/record.rs` | 161 | 144 | 寫這一輪的事件、記一步 |
| `turn/rebuild.rs` | 61 | 50 | 從事件表重組訊息 |
| `turn/batch.rs` | 181 | 154 | 一步的呼叫：依序過閘、並行跑、同路徑排隊 |
| `turn/args.rs` | 78 | 64 | 讀參數（含好幾段 JSON 黏在一起） |
| `turn/call.rs` | 384 | 337 | 呼叫模型、後備模型 |
| `turn/model_use.rs` | 40 | 29 | 模型的小零件：思考等級、換模型的原因、事件裡的模型、花多久 |
| `turn/exec.rs` | 436 | 378 | 一個呼叫：過閘、執行、插話 |
| `turn/goal_end.rs` | 289 | 236 | 停下來時：接著做、目標的提醒、驗收的結果 |
| `turn/verify.rs`、`verify_look.rs` | 300 | 262 | 目標的驗收（另一次只看不改的模型呼叫） |
| `turn/plan.rs` | 116 | 96 | /plan 規劃中只准看；一輪開始時照指令改筆記（換目標、核准、放棄） |
| `turn/pause.rs` | 176 | 145 | 步數上限卡、卡住卡 |
| `turn/context.rs` | 249 | 210 | 太長時的摘要、收合 |
| `turn/host.rs` | 208 | 175 | 外接 Agent 的一輪 |

（machine、turn、start、exec、goal_end、plan 2026-12-22 量，call、model_use、verify 2026-12-09，其他 2026-12-03；`wc -l` 和 `grep -vcE '^\s*(//|$)'`。改了迴圈就重量一次。核心的上限由 `scripts/check-loop-core.mjs` 擋（檔案清單和上限只寫在那裡，`make check-fast` 每次跑），超過就照職責拆成 `turn/<零件>.rs`，不准改算法。）

## /plan、/goal、/check、/review、/btw（引擎做到的，不只是提示詞）

- **哪一種回合**：`crates/agent/src/goal/mode.rs` 看這一輪開始時使用者最新的一則訊息：`/plan …` 或「計畫要改」開頭＝規劃；「照這個計畫做」開頭＝核准；`/check` ＝檢查；`/review` ＝檢查改動（沒有專案就是一般回合）；「放棄計畫」「放棄目標」（或 `/goal clear`／`取消`／`放棄`）＝放棄；其他是一般回合。不另外存狀態。
- **工作中送來的指令**：`interject/command.rs`。指令一定自己開一輪（INV-turn-5）：「立刻插話」、放棄類、或正在跑的那一輪在等使用者時，停下那一輪馬上開；排隊的等這一輪結束。不會被當成插話或提問卡的答案。
- **換目標、放棄、核准**：`turn/plan.rs` 在一輪開始時改筆記（純函式在 `goal/notes.rs`）。`/goal <新的>` 換掉舊目標，同一個目標再打一次就接著做；放棄目標清空筆記；`/plan` 的目標另外記，放棄計畫就回到規劃前的筆記，核准後只剩計畫自己的目標和驗收（INV-goal-1）。
- **旁問 `/btw`**：不是回合。`crates/agent/src/aside.rs` 把這段對話投影成跟一輪一樣的訊息，接上問題，問一次 Bot 的模型（沒有工具），`POST /api/threads/{id}/btw` 用 SSE 串流回去。不拿討論串的鎖、不寫討論串的事件，只寫一筆沒有 `thread_id` 的 `model.call` 算用量（INV-btw-1）。之前的問答由網頁自己帶（`web/src/features/chat/useBtw.ts`），關掉、換對話或重新整理就沒了。群組不能用。
- **規劃只准看**：`turn/plan.rs` 在 `turn/exec.rs` 的 `admit`（和外接 Agent 的權限詢問 `turn/host.rs`）擋下 `anybot_core::plan_allows` 不允許的呼叫；允許清單在 `crates/core/src/looks.rs`（讀檔、搜尋、讀網頁、截圖等只看的動作，加上 use_skill、ask_user、work_notes、use_machine；沒列的工具一律當作會改東西）。規劃的回答不會被「接著做」叫回去。計畫寫進工作筆記的「計畫目標：」，核准那一輪開始時引擎把它換成「目標：」並提醒照筆記做完。
- **目標**：工作筆記裡打勾框的「目標：」「驗收：」「不做：」（`goal/notes.rs`）。目標還開著時停下來：交回給使用者的說法（`goal/bail.rs`）→ 要它自己做；還有沒勾的步驟 → 提醒下一步、還沒過的驗收、做了多久；說做完了（沒有沒勾的步驟，或這一輪把目標打勾）→ 驗收（`turn/goal_end.rs`）。
- **驗收**：`turn/verify.rs` 另外呼叫一次 Bot 的模型（看不到圖時換一個看得到的），只給 `can_look` 的工具、每個呼叫再用 `only_looks` 檢查，經過權限閘和秘密過濾但不寫進對話（`turn/verify_look.rs`）；它讀的是目標、驗收條件、工作筆記、上一輪沒過的地方和這一輪的工具紀錄摘要（`goal/digest.rs`，最新兩張圖），不是整段對話；回 `{passed, gaps, blocking}`（`goal/verdict.rs`）。寫 `goal.verdict` 事件，聊天在回答下面顯示一行（`web/src/features/chat/GoalVerdictLine.tsx`）。沒過：目標改回沒勾、缺的地方交回去；連兩輪沒過而且缺的不一樣 → 先要它想原因換方法；`needs_person` → 卡住卡；一輪最多 5 次驗收，再沒過也是卡住卡。`/check` 的回合結束時跑同一個驗收，對照的是它之前的那個要求。
- **檢查改動**：`/review` 的回合丟掉先前的討論（`turn/rebuild.rs` 的 `began`），只給看的工具加 `read_changes`、`mark_change`（`crates/files/src/keep/review.rs`）；標的問題是 `review.mark` 事件，`GET /api/threads/{id}/review` 給「改動」面板畫在那一行。
- **外接 Agent 自己的指令**：Bot 的主模型是外接 Agent 時，`/` 選單後面接著它自己列的指令（`GET /api/threads/{id}/agent-commands`，`provider/src/acp/commands.rs`；問過的記在 `acp/pool.rs`，沒問過就起一次只問清單、不送話）。使用者打的 `/…` 不是 AnyBot 的，就放進 `Request::command`，外接 Agent 認得才原樣送，會繞過權限閘的一律當一般的字（INV-acp-3）。圖片在同一次請求裡一起送（`acp/prompt.rs`），指令那次圖片在前面。
- **改完自己把關**：寫程式的對話裡 Bot 說做完時，`turn/reply/work.rs` 依序跑型別檢查、使用者替專案設的指令（`project_checks` 表，`PUT /api/projects/check`）、提醒去看改到的畫面；沒過就把結果交回去修。

## 自己回來跟進、自己修（INV-follow-1、2，INV-turn-8，INV-flow-3）

等待時只記一個時間（事件 `follow.set`），不問模型，所以不花 token；上限都在 `crates/core/src/limits.rs`。

- **模型服務中斷**：一輪失敗後，`crates/agent/src/follow.rs` 的 `plan_follow`（`runner.rs` 在對話閒下來時叫）看錯誤種類：連不上或暫時錯誤隔 1、5、15、60 分鐘再試，額度用完隔 1、3、5 小時；其他錯誤或試完了寫 `follow.gave_up`，`server/src/push/notify.rs` 通知使用者。工作流的卡片會等再試的結果（`answer.rs` 的 `turn_end`），但只試前三次、額度用完不等，免得後面的執行一直排隊；另一個 Bot 問的不試，由問的 Bot 自己處理。
- **Bot 約時間回來**：`wait` 超過 600 秒就不佔著等（`crates/tools/src/follow.rs`），這一輪結束，時間到由 `Agent::follow_up` 開新的一輪。有人在等這段對話的答案時（工作流的卡片、別的 Bot 的問題）照舊最多等 600 秒。
- **卡住**：`turn/pause.rs` 先照模型自己分析的第一個方法做，不行才跳卡。
- **工作流失敗**：`crates/flows/src/timer/after.rs` 開一段「〔修理〕」對話交給失敗那張卡的 Bot，照它自己的權限查和改；修好後跑成功一次，自己暫停的排程就恢復。

## 即時畫面和取得控制權（#127）

- 鎖在主機：`server/src/screen_hold.rs` 每台機器記一份「哪個 Bot、哪段對話」（只在記憶體，120 秒或一輪結束放掉，`Curators` 把 turn_ended 同時通知記憶和鎖）；本機的 `computer` 工具包 `HeldComputer`，手腳的由包住 Hub 的 `HeldMachines` 擋（`screenshot`、`zoom` 不擋）。別的對話在用時**排隊**（`ScreenHold::queue`：一輪結束、交還或 120 秒到就醒，按停止就不等，最多 10 分鐘；等的時候步驟顯示 `@i18n:screen_queue`）。**Bot 自己的桌面**（Linux 有 Xvfb，需要清單的 `own_desktop`）：本來要排隊的 Bot 改拿一個自己的桌面（`screen/src/xvfb_desk.rs`：同一個使用者起 `Xvfb :90～189`、自己的 `dbus-daemon`（單一實例的程式開在這裡、AT-SPI 也分開）、有 openbox 就起 openbox（管焦點和 `_NET_ACTIVE_WINDOW`），驅動和它開的程式拿 `DISPLAY=:N`、去掉 `WAYLAND_DISPLAY`、`GDK_BACKEND=x11` 等；同一個 process group，看門狗在 AnyBot 死掉時收掉）。`screen/src/desks.rs` 的 `Desks` 照 Bot 記（跨回合沿用，閒置 10 分鐘或 AnyBot 停止時關掉，關掉時連 `DISPLAY=:N` 的程式一起結束），之後這個 Bot 的螢幕動作都去那裡、不再拿主機的鎖。手腳：主機看手腳回報的能力（Linux＋`own_desktop`）決定，轉送時在參數加 `desk`（正在用螢幕的 Bot 名字），手腳的 `computer`（`Screen::desk_tools`）就跑在它自己的桌面；手腳桌面的即時畫面還看不到。即時畫面：`/screen/live` 和 `/screen/stream` 帶 `?thread=` 時，主機上那段對話最後用的自己的桌面優先（影片用負數的 key），抽屜和獨立視窗都帶。Mac 只有一個指標和鍵盤焦點，只排隊。使用者按「我來操作」（`PUT /api/machines/{id}/screen/taken`；瀏覽器是 `PUT /api/threads/{id}/browser/taken`，兩邊都寫 `live.taken`／`live.given_back` 事件，`GET /api/threads/{id}/live` 說這段對話的「Bot 的畫面」是瀏覽器還是哪台機器的螢幕）後 Bot 的動作等，交還後那一步不做、請 Bot 先截圖。
- 看：狀態和輸入走 `GET /api/machines/{id}/screen/live`（WebSocket：下行文字是 `state`，上行是使用者的輸入，`api/live_ws.rs`；瀏覽器分頁的 JPEG 幀還走這條）；畫面是 WebRTC 的 H.264 影片：網頁 `POST /api/machines/{id}/screen/stream`（`api/screen/stream.rs`）送 offer、拿 answer，影片從伺服器的 UDP 埠（7810～7899，位址用網頁連進來的 Host）直送。1.5 秒連不上（反向代理、SSH 通道、防火牆）就改走 `GET /api/machines/{id}/screen/video`（`api/screen/video.rs`，網頁同一個埠的 WebSocket：下行每則是 1 個位元組「是不是 key」加一個存取單元，上行每收一張回一則），網頁在 `web/src/lib/screenVideo/` 自己包成 fMP4 交給 Media Source 播，http 也能用；兩條線都 4 秒沒新畫面就重連，重連帶 `?again=true`（不叫醒休眠的螢幕）。桌面重開時 `Backend` 回 `Error::Gone`，`Prepared` 放掉它，有人在看就由 `revive` 重新打開。本機的畫面由 `server/src/video.rs` 的 `LocalProducer` 抓＋`anybot-stream` 編碼（抓用 `Backend::look`：X11 用 DAMAGE 知道變了沒、用 MIT-SHM 共用記憶體拿像素，wlroots 用 screencopy，都是螢幕原本的大小）；每個觀看者的線路各自算能吃哪一級（WebRTC 看 RTCP 的延遲和掉包，WebSocket 看頁面多久回一則），手腳看送到主機要多久；手腳在自己那邊抓和編碼（`HandVideo`），H.264 存取單元包成二進位訊息（第一個位元組 1、第二個是不是 key、後面是 Annex B）走手腳連線，主機的 `HandProducer` 收了丟進同一個 `Streams`；沒人看就停，多人共用一個編碼器，新觀看者或掉幀就要手腳從 key 重來（`Watch{on}`，PROTOCOL 4）。
- 手腳上的瀏覽器分頁同一個模式：`Watch{on, thread}`、`Input{input, thread}`，手腳用 `Stream{id:"live:<對話>", kind:"browser"}` 回 `{event: state|frame, body}`（`LiveBrowser`、`browser/src/follow.rs`）；`GET /api/threads/{id}/browser/live`（同樣一條 WebSocket）依這段對話最後一次 `browser` 呼叫（`tool.call` 事件，`api/live.rs` 的 `pictures`，回合結束後仍成立）決定轉送手腳還是看主機自己的分頁；主機用 `HeldMachines` 在使用者接手時擋住送往手腳的 browser 呼叫。
- 瀏覽器的彈窗和工具列（#526）：`Instance::start` 對整個瀏覽器開 `Target.setAutoAttach`（先擋住、只收 page）和 `setDiscoverTargets`；新分頁（含 `window.open`、`target=_blank`、登入彈窗）由 `browser/src/pool/popups.rs` 認出開它的分頁（`openerId`），加進同一輪的分頁，`Page::attach_from` 在第一個請求前就帶著開啟者的對話，所以守門照常問、即時畫面自動切到最新用的分頁、關掉回原分頁、`tabs` 動作也列得出來。工具列（上一頁、下一頁、重新整理、網址、分頁清單）走「人的輸入」同一條線：`{type:"nav"|"tab"}` 進 `Browser::input`（`pool/toolbar.rs`，主機和手腳共用），網址要先過 `Page::check_typed`（和 Bot 開網址同一個問法）；`state` 事件的 `tabs` 給清單。
- 示範一次就學會：即時畫面下面的「示範給 Bot 看」（`features/live/LiveFoot.tsx`、`TeachDialog.tsx`）→ `PUT /api/threads/{id}/show`（`server/src/api/show.rs`）把畫面交給使用者，之後每個輸入**做之前**先看它落在什麼上面（`Spot`，在 `tools`）：分頁問網頁（`browser/src/spot.rs`、`js/spot.js`，進得去 shadow root 和同源的框），主機螢幕問無障礙清單（`screen/src/lookout.rs`，每 0.4 秒先看好，不讓點擊等）；`server/src/shows.rs` 用 `skills/src/show.rs` 記成一步一步（只在記憶體，最多 150 步、一小時）。「寫成技能」（`POST …/show/learn`）用 Bot 自己的模型寫成待安裝的草稿，走原本的技能確認卡。示範時分頁由 `browser/src/pool/own.rs` 拿著：Bot 那一輪結束不關；已經關了就在 Bot 最後那一頁開一個使用者自己的，交還就關。在自己的分頁打網址只看規則有沒有擋，不出核准卡。只有主機的畫面能示範。
- 操作：走同一條 WebSocket 的上行，只有 taken 時收；不過權限閘，記一筆 `screen.input` 事件（不記打的字；一直轉的滾輪一秒記一筆；寫入在背後做，下一個操作不等它）。堆著的移動、滾輪先合併再做（`machine/src/inputs.rs` 的 `merge`，主機 `api/live_ws/queue.rs` 和手腳共用），手腳照送來的順序一個一個做。每個頁面一個 `screen/src/person.rs` 的 `Person`（手腳上一個）：沒有字的鍵、修飾鍵、滑鼠鈕真的按住（`Act::Hold`、`Act::Press`，重複由那個桌面自己做），網頁每 80 毫秒送一次 `held` 說還按著哪些（`web/src/lib/liveHeld.ts`），沒說到或安靜下來就放開（INV-live-9）；有字的鍵和文字還是整下送，避開那邊的輸入法。滾輪 `Act::Wheel`：滑鼠以格算（一格 100）、觸控板以像素算（`fine`），X11 只有整格所以累積到一格才轉。能不能按住由 `Input::holds` 說（Mac 和驅動程式代打的 Windows 不能，修飾鍵跟著動作一起送）。全螢幕是網頁的 Fullscreen API（`web/src/lib/useFullscreen.ts`），https 時另外用 Keyboard Lock 拿到 Esc、Alt+Tab、Win 鍵。
- 假螢幕：cargo 功能 `fake-screen`（app、server），資料夾裡有 `fake-screen` 檔才啟用，e2e 和 `make run-fake-screen` 用，正式建置沒有。

## MCP 畫面（MCP Apps，`io.modelcontextprotocol/ui` 2026-01-26）

MCP 伺服器的工具可以用 `_meta.ui.resourceUri` 指一個 `ui://` 的 HTML 畫面（`text/html;profile=mcp-app`）；Bot 叫了這個工具，畫面就畫在那一輪的回答下面，人可以直接在聊天裡用。

- **宣告**：`mcp/src/slot.rs` 的 `Watcher::get_info` 在 MCP `initialize` 的 `capabilities.extensions` 放 `{"io.modelcontextprotocol/ui": {"mimeTypes": ["text/html;profile=mcp-app"]}}`（rmcp 3.12.1 的 `ClientCapabilities.extensions`，SEP-1724）。
- **誰能叫**：`app.rs` 的 `ui_meta` 讀 `_meta.ui.resourceUri`（也收舊的 `_meta["ui/resourceUri"]`）和 `visibility`（沒寫＝`["model","app"]`）。沒有 `model` 的工具不變成 `McpTool`，Bot 和經 AnyBot 橋的外接 Agent 都看不到；每個 Slot 留全部工具（`remotes`），畫面只能叫**同一個伺服器**、`visibility` 有 `app` 的工具（`slot/screen.rs` 的 `app_call`），不是 `readOnlyHint` 的要先經過人同意（`confirmed`，沒有就回 `mcp_app_confirm`）。
- **模型看到的和畫面看到的**：有畫面的工具，模型只拿到一般的文字結果（`structuredContent` 不給模型、也不在沒有文字時轉成 JSON）；`tool.finished` 的 `detail` 是 `{kind:"mcp_app", server_id, server, tool, resource_uri, args, result:{content, structuredContent?, isError?, _meta?}}`（文字每段 16,000 字、內容 512 KiB、structuredContent 256 KiB 為限；第一張圖照樣存成檔案，放在 `detail.picture`，`agent/prompt/shots.rs` 照樣給看得到圖的模型）。連線失敗時 `result` 是 `null`，畫面收到 `tool-cancelled`。
- **API**（`server/src/api/mcp/app.rs`，要登入）：`GET /api/mcp/{id}/ui?uri=ui://…&tool=…` → `{html, csp, permissions, prefers_border, tool}`（`resources/read`，text 或 base64 blob；每個 Slot 快取，設定一改就換 Slot）；`POST /api/mcp/{id}/app/call {tool, arguments, confirmed?, thread_id?}` → `tools/call` 的結果，每次真的叫了就在對話寫一筆 `mcp.app_call`；`POST /api/mcp/{id}/app/read {uri}`；`POST /api/threads/{tid}/app-context {server_id, tool, content, structuredContent}` 寫 `mcp.app_context`。錯誤碼 `mcp_app_tool_refused`／`mcp_app_confirm`／`mcp_app_bad_uri`／`mcp_app_no_page`／`mcp_app_server_off`。
- **留給模型的畫面內容**（`ui/update-model-context`）：`agent/src/prompt/screens.rs` 收上一則人的訊息之後的 `mcp.app_context`，每個畫面（伺服器＋工具）只留最新一份，接在下一則人的訊息後面（`words::app_context`）；之前的訊息不變，提示詞快取不受影響。
- **網頁**：`web/src/ui/mcpApp/`：`protocol.ts`（主機端的 JSON-RPC：`ui/initialize`→等 `ui/notifications/initialized` 才送 `tool-input`、`tool-result`／`tool-cancelled`；`tools/call`、`resources/read`、`ui/message`、`ui/open-link`、`ui/request-display-mode`、`ui/update-model-context`、`size-changed`、`ping`、`host-context-changed`、卸下時 `ui/resource-teardown`；只收那個 iframe 的 `contentWindow` 來的、格式不對就丟掉）、`csp.ts`（CSP 和 `allow`）、`styles.ts`（主題變數換成規格的 `--color-*`／`--font-*`／`--border-radius-*`）、`McpAppFrame.tsx`（畫面、確認對話框、全螢幕）；`features/chat/McpAppCards.tsx` 照 `detail.kind == "mcp_app"` 在回答下面畫（像 `FileCards`），重新載入也從存下的 args／result 再畫一次。

**安全和跟規格不一樣的地方**（AnyBot 是區網裡自己架的伺服器，沒有第二個網域可以放沙盒代理頁）：
- **沙盒**：規格要網頁型主機用「不同源的代理 iframe ＋內層 iframe」兩層。我們只用一層：`srcdoc` 的 iframe，`sandbox="allow-scripts"`、**不給 `allow-same-origin`**，所以畫面是不透明來源（opaque origin），碰不到 AnyBot 的 cookie、localStorage、DOM，也打不到 AnyBot 的 API（沒有同源憑證）；它只能用 postMessage 跟主機說話，主機只認那個 iframe 的 `contentWindow`。沒有 `sandbox-proxy-ready`／`sandbox-resource-ready` 這兩個保留訊息。`_meta.ui.domain`（專屬網域）不支援。
- **CSP**：在頁面最前面（doctype 後）插 `<meta http-equiv="Content-Security-Policy">`，所以在第一個 script 之前就生效。沒宣告時用規格的預設（`default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' data:; connect-src 'none'`，另加 `base-uri 'self'`）；有宣告時照規格的組法，`connect-src` 沒宣告就是 `'none'`（規格的範例寫 `'self'`，但不透明來源的 `'self'` 沒有意義），`frame-src` 預設 `'none'`、`object-src 'none'`、`base-uri` 預設 `'self'`。只加宣告的網域，而且只收 `http(s)://`、`ws(s)://` 加主機名（可 `*.` 萬用子網域）的寫法，含引號、分號、空白、`*` 的整個丟掉。srcdoc 也會繼承 AnyBot 自己頁面的 CSP（如果有）。
- **權限**：`allow` 只給 `clipboard-write`（有宣告 `clipboardWrite` 時）；相機、麥克風、位置一律不給（`hostCapabilities.sandbox.permissions` 照實說）。在 http 打開時瀏覽器本來就不給剪貼簿。
- **顯示方式**：只有 `inline` 和 `fullscreen`（跟答案裡的互動內容同一個全螢幕外框）；要 `pip` 回目前的方式；畫面宣告了 `availableDisplayModes` 而沒有要的那個也回目前的。`prefersBorder` 不理：一律在 AnyBot 的卡片外框裡（規格允許主機決定）。
- **代替人說話**：`ui/message` 只收 `role: "user"` 的文字，跟答案裡的互動內容一樣，只在人剛點過畫面（焦點在那個 iframe）時送、1.5 秒最多一則；`ui/open-link` 只開 http(s)，用新分頁 `noopener`。
- 沒做：`ui/download-file`、`tool-input-partial`（工具參數串流）、`sampling`、`tools/list_changed` 對畫面的通知、App 自己提供的工具（`appCapabilities.tools`）。

## 互動頁面（Pages 畫布）與沙盒元件套件（Widget Kit）

- **資料與工具**：Bot 可用 `page` 工具（`crates/server/src/page_tool.rs`）建立或更新獨立互動頁面；頁面與版本紀錄存在 `store/src/pages.rs`，變動時寫 `page.changed` 事件，HTTP 在 `crates/server/src/api/pages.rs`（清單、詳情、建立、更新／釘選、刪除、版本還原）。
- **網頁呈現**：`web/src/features/pages/` 提供聊天旁的寬抽屜 `PageDrawer`（收到該對話的 `page.changed` 自動展開，狀態在 `web/src/lib/pageDrawerStore.ts`）、獨立頁面庫 `PagesPage`（`#/pages`、`#/pages/<id>`），以及共用的沙盒畫布外框 `PageFrame`（原始碼切換、複製、下載 HTML、版本還原、一鍵存成記憶筆記）。
- **沙盒元件套件（Widget Kit）**：`web/src/ui/markdown/widget/kit/`（`base.ts`、`parts.ts`、`interactive.ts`、`chart.ts`、`css.ts`）以 `fn.toString()` 注入不透明來源的 `srcdoc` iframe（`sandbox="allow-scripts"`，與聊天的 `widget` 區塊共用同一套元件與主題變數）。提供純前端 0-token 互動元件（`<ab-card>`、`<ab-grid>`、`<ab-stat>`、`<ab-tabs>`、`<ab-collapse>`、`<ab-filter>`、`<ab-table search sort export>`、`<ab-checklist>`、`<ab-slider>`、`<ab-chart export>`、`<ab-diff>`）以及透過 `window.anybot.send(...)` 回送訊息的表單／選項（`<ab-choice>`、`<ab-form>`）。

