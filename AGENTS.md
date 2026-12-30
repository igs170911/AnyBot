# AnyBot2 · 給 agent 的規則（開工前讀完）

一次做一個「直的切片」：使用者看得到、能親手試的一個小功能。這份是**開發規範的唯一來源**；規範改了就改這份，不要只記在對話裡。

## 一、按需參考文件（不要一次全讀）

| 何時讀 | 位置 | 內容 |
|---|---|---|
| 擔任監督者（設計、拆票、審核） | `docs/SUPERVISOR.md` | 監督者規範與審核流程 |
| 做任何畫面之前 | `docs/UI.md` | 頁面範本、token、元件與用詞（與本文衝突時以它為準） |
| 找 crate、依賴方向、請求與事件流 | `docs/ARCHITECTURE.md` | crate 地圖、依賴圖、事件表、型別產生 |
| 新增或修改系統不變量 | `docs/INVARIANTS.md` | `INV-<區>-<n>` 清單（須有測試註解 `// INV-...` 點名） |
| 讀票與規格 | Leantime `http://10.0.0.25:8090`（專案 id＝`2`） | wiki「📘 產品規格（新版）」；連不上時紀錄寫 `docs/LEANTIME-PENDING.md` 標「待搬」 |

## 二、工作流程（Leantime 切片與子任務）

- 狀態即時改：`3` 新增、`4` 進行中、`2` 等待批准、`1` 正受阻礙、`0` 完成。
- 一個子任務＝一次 commit：
  1. 只讀票上點名的規格條目與相關程式碼，不要四處逛。
  2. 子任務設 `4`，開始實作。
  3. 只跑這次寫到、改到的測試（`cargo test -p <套件> <名稱>`、`npm exec --no -- vitest run <檔>`）→ `git commit`（pre-commit 自動跑 `make check-fast`）→ 寫紀錄進子任務描述 → 設 `0`。
  4. 整張票子任務都完成：有畫面的票**只跑自己的 e2e 規格**（`./scripts/e2e.sh <自己的>.spec.ts`，不跑全套）→ 照票上「親手試」跑一次（碰真資料或畫面時用 `scripts/try-real.sh start`／`stop` 在使用者資料複本上試）→ 票設 `2`，描述末尾加「給你驗收」。使用者驗收過才設 `0`。
- **卡住超過 15 分鐘**或需求與規格衝突：票設 `1`，描述末尾加「卡住」（卡在哪、有哪些選項）後停下來。
- **過夜或長時間自主工作**：開工前在票（或 `docs/LEANTIME-PENDING.md`）寫明：①可驗證的完成條件（指令、測試、截圖）；②決定紀錄；③卡住出口（同一問題試兩種修法都不行時，先寫下共同假設並直接驗證；卡住超過 1 小時就停下來寫原因改做別的）。

## 三、絕對規則（機器無法自動檢查的紅線）

1. **Git 與權限**：不 push、不建遠端 repo、不改歷史（不 rebase／amend／reset／squash；做錯就補新 commit）。不 `--no-verify`，也不用底層 git 指令繞過 hook。被權限系統擋下的動作不准繞過，停下來回報。
2. **程序與環境**：不准 `pkill`／`killall`（只用 PID 停自己開的程式，停服務用 `make stop`）。等背景工作用工具的背景執行，不寫 `while pgrep`／`until` 輪詢。不動這台電腦上已在跑的 Docker。暫存檔放 `target/`（測試用 `anybot_store::scratch`），不寫 `/tmp`。不把金鑰、帳號、個資放進 repo。
3. **程式碼紀律**：不關掉靜態檢查（`#[allow`、`#[expect`、`biome-ignore`、`@ts-ignore`、`@ts-expect-error`），改程式讓它過。不讀環境變數（設定全放資料庫，由 `core` 清單讀）。不用裸 `npx`（改用 `npm run` 或 `npm exec --no -- <工具>`）。不自己加新關卡或開新頂層資料夾，覺得需要交回監督者。
4. **不猜測**：規格沒寫、既有行為也看不出來時，票設 `1` 寫進「卡住」。
5. **測試以真的為主（#585）**：
   - 免費真測試以 `real_` 開頭並標 `#[ignore]`，由 `make check-all` 跑：模型打 husky（`~/.config/anybot-dev/husky.url`／`husky.key`，不進 repo／日誌／截圖）；瀏覽器用真 Chromium 開公開網站（不登入使用者帳號、不解驗證碼）；真桌面走 `make real-desktop`（`notify-send`＋`flock target/real-desktop.lock`，跑完關掉自己開的視窗）。拿不到真環境時要明確失敗，不准默默換假。
   - **要花錢的不進常規檢查**：Grok 看圖（`paid_xai_*`、`~/.config/anybot-dev/xai.*`，圖 ≥ 512px）、外接 Agent（`paid_acp_*`）、e2e `@paid` 只在使用者要求時跑 `make paid`。
   - 模擬／假物件只用於真的做不出的錯誤（500、逾時、額度用完、斷線、怪格式）與靜態檢查；不碰系統 keyring（資料夾放 `master.key`）。
6. **修 bug 必附測試與屬性測試（#689）**：測試必須先在修前失敗、修後通過，兩次結果寫進紀錄的「驗證」。屬於「一類輸入」（字串、數字範圍、順序、時間、編碼等）的錯誤改寫成屬性測試（`proptest`／`fast-check`），反例檔 `proptest-regressions/` 一起 commit。
7. **不變量紀律（#690）**：新功能帶出新的「一定成立」規則，同一次 commit 加進 `docs/INVARIANTS.md` 並附帶 `// INV-...` 測試；修改既有不變量須先改文件說明原因，不准只改程式讓測試過。
8. **效能結論**：宣稱「變快／省記憶體」前，改前與改後須用相同方法量測並列出限制（次數、資料量、機器），結論只能是「變快／變慢／量不出差別／不確定」。
9. **HTTP 區網限制**：使用者常以 `http://區網IP:7700` 開啟；剪貼簿一律走 `web/src/lib/clipboard.ts` 的 `copyText()`，service worker、PWA 安裝、系統通知在非 HTTPS 下須提示打開 HTTPS。

## 四、關卡與驗證策略

- clone 後跑一次 `make hooks` 裝 `pre-commit`（`make check-fast`）與 `commit-msg`（修 bug 附測試）。
- **關卡來源即程式碼與設定檔**：檔案長度（500 行）、fmt、clippy（`-D warnings`、函式 80 行、複雜度 20、禁 `unwrap`/`unsafe`/`mod.rs`/`env::var`）、crate 依賴與外部 IO crate 白名單（`scripts/deps-allowed.json`）、迴圈核心行數、提示詞預算、模組測試覆蓋、i18n、工具包裝器、網頁規則（精確版本、`copyText`、跨 feature 隔離、`features/` 禁直呼 `fetch`）、設計值（`check-ui`）、doc／doctest、未用依賴、FR 對照、覆蓋率棘輪全部由 `Makefile` 與 `scripts/check-*.mjs` 自動執行並報告修法。
- **棘輪與清單只能往好處動**：覆蓋率下限（`scripts/coverage-floor.json`）只升不降；提示詞預算（`scripts/prompt-budget.json`）只降不升（除非使用者明確同意並在 `raises` 登記）；`test-allow.json`、`ui-allow.json`、`fr-scope.json` 的 `untested` 只減不增。
- **測試集中到最後跑**：單票開發只跑相關單元測試與自己的 `./scripts/e2e.sh <spec>`；一批票合進 `main` 交驗收前，在 `main` 上跑一次 `make check-all`。
- **e2e 共用狀態**：全套 e2e 共用伺服器，由 `web/e2e/stateGuard.reporter.ts` 檢查跨檔汙染；改了共用設定須在 `afterAll`／`finally` 還原，大量自建 Bot 在 `afterEach` 刪除。
- **降優先權**：在正式主機同一台手動跑長時間 cargo／npm 指令時加 `nice -n 19 ionice -c3`（`make check` 以上已由 `scripts/lowprio.sh` 自動處理）。

## 五、結構與程式碼慣例

- **拆檔與拆 crate**：邊界清楚或超過 ~12,000 行拆獨立 crate（往下依賴，不循環，不回頭依賴 `agent`／`server`）；檔案到 **400 行**就照職責拆（500 行為硬上限）；依賴只加在用到的 crate。新增 crate、改依賴方向或加子系統時，同一次 commit 更新 `docs/ARCHITECTURE.md`、`README.md` 與 `scripts/deps-allowed.json`。
- **Rust**：每檔首行 `//!` 說明職責；短單元測試放同檔 `#[cfg(test)]`、長放 `名稱/tests.rs`、整合測試放 `crates/<c>/tests/`，假伺服器放 `test_support.rs`。SQL 只在 `store`；已 commit 的 migration 不准改，新檔只在 `db/migrate.rs` 清單尾端追加。錯誤用各 crate 的 `thiserror::Error`（給人看的中文寫在最靠近使用者那一層）。`desktop/` 是獨立 workspace，不依賴 `crates/`，遵守相同 lint 規則。
- **網頁**：元件檔大寫開頭，其餘小寫開頭；測試放被測檔旁（`x.test.ts`）。資料異動透過 SSE 事件串流同步其他開著的分頁。大套件（mermaid 等）用動態 import；字型只帶 woff2。裝新套件須在紀錄「決定」寫原因。
- **i18n（#256）**：畫面顯示字放 `web/src/i18n/zh-TW.ts` 與 `en.ts`，程式用 `t()`／`useT()`；伺服器給畫面送代碼＋參數（`{error, code, params}` 或 `@i18n:{...}`，網頁用 `lib/codedText.ts` 翻）；伺服器自排版字放 `crates/core/src/catalog/`；日誌與 CLI 寫英文；送模型的提示詞檔登記在 `scripts/check-i18n.mjs` 的 `MODEL`。
- **畫面（詳見 `docs/UI.md`）**：一律使用 `ui/Page`、`ui/` 共用元件與 `theme/` CSS token；圖示用 `lucide-react` 不用 emoji；Bot 回覆支援完整 Markdown／程式碼／表格／數學式／圖片／流程圖，純文字預覽用 `plainText`。彈出元件一律用 `web/src/ui/usePlacement.ts` 定位並加入 `web/e2e/expand.spec.ts`。有畫面的票 e2e 須在 `1440×900` 截圖存 `target/screens/`，並與設計圖核對。

## 六、分工、審核與紀錄格式

- **分工**：監督者（Opus）負責設計、拆子任務、審核（最多兩輪，剩餘開新票）與改規格；實作（Sonnet）照子任務寫程式與測試，遇設計缺口交回監督者；雜事（Haiku）做機械性整理。
- **commit 訊息**：一行繁體中文，`M<里程碑>-<切片>.<子任務>：做了什麼`（審核後修正寫 `… 修正：…`；僅改文件／設定寫 `文件：`／`設定：`）。
- **子任務紀錄（繁體中文，短，HTML）**：

```html
<p><b>改了</b>：檔案清單</p>
<p><b>決定</b>：設計決定與原因；偏離設計處要標出</p>
<p><b>舊版對照</b>：參考了哪些舊版行為與刻意不同處</p>
<p><b>驗證</b>：跑了什麼與結果最後 5 行內（附證據；修 bug 附修前失敗＋修後通過）</p>
<p><b>commit</b>：hash</p>
```
