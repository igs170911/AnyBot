# AnyBot2 · 給 agent 的規則（開工前讀完）

AnyBot 的新版。一次做一個「直的切片」：使用者看得到、能親手試的一個小功能。

## 一、在哪裡

| 位置 | 是什麼 | 能做什麼 |
|---|---|---|
| 這個 repo | 新版 | 你工作的地方 |
| `~/Documents/AnyBotNext/old/AnyBot/` | 舊版，**行為的參考答案** | 只能讀、grep；不准改 |
| `~/Documents/AnyBotNext/old/AnyBot/docs/feature-map/<區>.md` | 舊版每一區的行為 | 要碰哪一區就先讀那一份 |
| `~/Documents/AnyBotNext/old/AN/` | 寫到一半的重寫版 | 用得到就撿過來；不准改 |
| Leantime wiki「📘 產品規格（新版）」 | **新版規格**（01～18 功能、19 畫面、20～24 系統） | 票上會寫要讀哪一頁的哪幾條 |

## 二、工作單位＝Leantime 的一張票

- 專案 id＝**2**。里程碑 M0～M7 是 type=milestone 的票。
- 狀態：3 新增、4 進行中、2 等待批准、1 正受阻礙、0 完成。
- 每張切片票有子任務；**一個子任務＝一次 commit**。

做一個子任務：
1. 讀票和子任務的描述。只讀它點名的規格條目和舊版檔案，不要四處逛。
2. 子任務設 4，開始做。
3. 做完：`make check-fast` 要綠 → `git commit` → 把紀錄寫進子任務描述（第七節）→ 子任務設 0。
4. 整張票的子任務都做完：照票上「親手試」自己跑一次，票設 2，描述最後加「給你驗收」。使用者驗收過才設 0。

卡住超過 15 分鐘，或要做的跟規格不一樣：票設 1，在描述最後加「卡住」一段，寫清楚卡在哪、有哪些選擇，然後停下來。

## 三、技術選擇（見 wiki 20）

- 伺服器：Rust（edition 2024）、tokio、axum；JSON API 加 SSE。
- 資料：SQLite（rusqlite，SQLite 編進執行檔），WAL；只有一條寫入的執行緒；所有事情都寫進一張事件表。
- 網頁：`web/`，TypeScript、React、Vite、Biome；建置後包進執行檔。套件用 npm。
- 一個執行檔 `anybot`，只收 `--data`；子指令只有 `join`、`reset-password`。
- **不准讀環境變數**；所有設定都在資料庫，從 `core` 的設定清單讀。
- 畫面照 wiki 19：版面照舊版；只有 Bot 頭像是像素風；圖示用 Lucide；**不用 emoji**；設定越簡單越好。

## 四、絕對規則

1. 不 push、不建遠端 repo。不准改 git 歷史（rebase、amend、reset --hard、squash）。
2. 不准用 `pkill`、`killall` 按名字殺程式；只能用 PID 結束自己開的程式。
3. 不准動這台電腦上 Docker 裡已經在跑的東西。
4. 暫存檔放 `target/`，不寫 `/tmp`。
5. 不准把金鑰、帳號、個人資料放進 repo。
6. 不准在程式碼裡關掉檢查（`#[allow`、`#[expect`、`biome-ignore`、`@ts-ignore`）：改程式讓它過。
7. 規格沒寫、舊版也看不出來的行為，不要猜：票設 1，寫進「卡住」。

## 五、關卡

**commit 前一定自動跑 `make check-fast`**：clone 下來後先跑一次 `make hooks`，之後檢查沒過就 commit 不進去。不准用 `--no-verify` 跳過。

一直開著（`make check-fast`，2 分鐘內跑完）：
- rustfmt、clippy `-D warnings`（不准 unwrap、expect、panic；函式最多 80 行）
- 測試
- 檔案最多 500 行
- 網頁的型別檢查和 Biome

現在不開、之後由使用者決定：程式裡不准有中文、完整的 OpenAPI、手機多情境端對端測試、Windows、發佈流程、依賴方向檢查。不要自己加新的關卡。

**完成**的定義：check-fast 綠；票上每條驗收都有對應的測試而且通過；「親手試」自己跑過。

## 六、模型分工

- **監督者（Opus）**：寫切片設計、拆子任務、審核每一張票、處理卡住的情況。
- **實作（Sonnet）**：照子任務描述寫程式和測試。描述已經寫清楚的，不需要再重新設計。
- **雜事（Haiku）**：純機械性的工作，例如格式、改名、搜尋、整理輸出。
- 遇到描述沒寫到的設計問題，不要自己決定：交回監督者。

## 七、紀錄格式（寫進子任務描述，繁體中文，短，HTML）

```
<p><b>改了</b>：檔案清單</p>
<p><b>決定</b>：這一步做的設計決定和原因；跟設計不一樣的地方要標出來</p>
<p><b>舊版對照</b>：參考了舊版哪些檔案、函式；哪裡刻意不照舊版</p>
<p><b>驗證</b>：跑了什麼，結果的最後 5 行以內</p>
<p><b>commit</b>：hash</p>
```

## 八、省 token

- 先讀舊版 feature-map 那一區，再 grep 舊版程式碼，只打開相關的函式。
- 測試只跑相關的（`cargo test -p <套件> <名稱>`），最後才跑 `make check-fast`。
- 輸出只貼最後幾行。不要重讀已經讀過的檔案；不要為了改幾行就整份重寫。

## 九、資料夾結構和寫法（一定要照做）

```
crates/
  core/      型別、設定清單。不做任何 IO，不依賴其他 crate
  store/     唯一碰 SQL 的地方
    migrations/NNNN_名稱.sql   一版一檔，只往前
    src/db/                    開檔、遷移、唯一寫入者
    src/<領域>.rs              一個領域一個檔：events、settings、auth、providers…
  agent/     對話引擎：討論串投影、組 prompt、跑一輪（串流、停止、後備模型、插話）
    src/<主題>.rs              projection、prompt、turn、interject、runner…
  provider/  模型服務
    src/<協定>/                openai/、anthropic/、acp/，各自一個資料夾
    tests/fixtures/            錄好的回應
  server/    HTTP
    src/auth/                  密碼、鎖定、session、裝置、登入檢查
    src/api/<資源>.rs          一個資源一個檔；路由集中在 api.rs
  app/       執行檔：只負責參數、開資料夾、把各模組接起來
web/src/
  lib/       共用的非畫面程式：api、router、事件串流
  ui/        共用的畫面元件（例如 Segmented）
  theme/  avatar/
  features/<功能>/   一個功能一個資料夾，元件、css、測試放在一起
                     例如 auth/、shell/、manage/、manage/system/、manage/models/
web/e2e/<功能>.spec.ts
scripts/     建置和測試用的腳本
```

**依賴方向**（只能往下）：`app` → `server` → `agent` → `provider`、`store` → `core`。`store` 和 `provider` 互不依賴。網頁只透過 `lib/api` 打伺服器。

**Rust 的寫法**
- 模組有好幾個檔案時，用 `名稱.rs` 加上 `名稱/` 資料夾，不用 `mod.rs`（clippy 的 `mod_module_files` 會擋）。
- 每個檔案第一行寫 `//!`，用一句話說這個檔案負責什麼。
- 單元測試：短的放在同一個檔案的 `#[cfg(test)] mod tests`；長的放 `名稱/tests.rs`。跨模組或要起程序的測試放 `crates/<c>/tests/`。
- 測試用的假伺服器和共用輔助函式放 `src/test_support.rs`（加 `#[cfg(test)]`）；錄好的資料放 `tests/fixtures/`。
- SQL 只能出現在 `store`。HTTP 只能出現在 `server` 和 `provider`。
- 錯誤用每個 crate 自己的 `Error` 列舉（thiserror）；給人看的訊息用中文，寫在最靠近使用者的那一層。

**網頁的寫法**
- 元件檔用大寫開頭（`ThemeCard.tsx`），其他檔案用小寫開頭（`api.ts`）。
- 測試檔放在被測的檔案旁邊（`x.test.ts`）。
- 一個功能資料夾不准 import 另一個功能資料夾裡的東西；兩邊都要用的，就搬到 `ui/` 或 `lib/`。
- 不用 emoji，圖示一律用 `lucide-react`；顏色只能用 `theme/` 的 CSS 變數。

**新增東西時**：先照上面找到它該放的位置；找不到合適的位置，就交回監督者決定，不要自己開一個新的頂層資料夾。

## 十、審核

監督者審一次，最多兩輪。第二輪還有的問題，開新票、下一片再修，不擋這一次。
