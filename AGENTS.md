# AnyBot2 · 給 agent 的規則（開工前讀完）

AnyBot 的新版。一次做一個「直的切片」：使用者看得到、能親手試的一個小功能。
這份是**開發規範的唯一來源**；規範改了就改這份，不要只記在對話裡。監督者另外照 `docs/SUPERVISOR.md`。

## 一、在哪裡

| 位置 | 是什麼 | 能做什麼 |
|---|---|---|
| 這個 repo | 新版 | 你工作的地方 |
| `~/Documents/AnyBotNext/old/AnyBot/` | 舊版，**行為和操作流程的參考答案** | 只能讀、grep；不准改 |
| `~/Documents/AnyBotNext/old/AnyBot/docs/feature-map/<區>.md` | 舊版每一區的行為，「使用者怎麼到」一節是操作流程 | 要碰哪一區就先讀那一份 |
| `~/Documents/AnyBotNext/old/AN/` | 寫到一半的重寫版 | 用得到就撿過來；不准改 |

上面三個舊版位置只在原本那台電腦上；這台找不到就跳過，不要到處找。
| Leantime（http://10.0.0.25:8090）wiki「📘 產品規格（新版）」 | **新版規格**：01～18 功能、19 畫面（含設計圖）、20～24 系統、23 里程碑 | 票上會寫要讀哪一頁的哪幾條 |
| Leantime 看板，專案 id＝**2** | 工作單位 | 見第二節 |

## 二、工作單位＝Leantime 的一張票

- 里程碑 M0～M7 是 type=milestone 的票（M1＝68）；M2 和 M3 之間插了 M2.5 整理程式（#257）。
- 狀態：3 新增、4 進行中、2 等待批准、1 正受阻礙、0 完成。**狀態要即時改**：開始做就設 4，不要做完才一起改。
- 每張切片票有子任務；**一個子任務＝一次 commit**。
- **Leantime 連不上時**（`curl -m 5 http://10.0.0.25:8090` 不通）：照樣做，紀錄改寫進 `docs/LEANTIME-PENDING.md`（一件事一段，格式跟第八節一樣，標「待搬」）。連得上之後監督者把它們搬成票和子任務，搬完的段落從檔案刪掉。

做一個子任務：
1. 讀票和子任務的描述。只讀它點名的規格條目和舊版檔案，不要四處逛。
2. 子任務設 4，開始做。
3. 做完：自己跑這次寫的、改到的測試（`cargo test -p <套件> <名稱>`、`npm exec --no -- vitest run <檔>`）→ `git commit`（commit 前自動跑 check-fast，只有靜態檢查，幾秒到一兩分鐘） → 把紀錄寫進子任務描述（第八節）→ 子任務設 0。
4. 整張票的子任務都做完：有畫面的票**只跑這張票自己的 e2e 規格**（`./scripts/e2e.sh <自己的>.spec.ts`，拍截圖用），**不跑 `e2e-changed`、不跑全套**→ 照票上「親手試」自己跑一次 → 票設 2，描述最後加「給你驗收」。使用者驗收過才設 0。

卡住超過 15 分鐘，或要做的跟規格不一樣：票設 1，在描述最後加「卡住」一段，寫清楚卡在哪、有哪些選擇，然後停下來。

## 三、技術選擇（見 wiki 20）

| 項目 | 選擇 |
|---|---|
| Rust | 版本釘在 `rust-toolchain.toml`（1.98.1），edition 2024；tokio、axum；JSON API 加 SSE |
| 資料 | SQLite（rusqlite，編進執行檔），WAL；只有一條寫入的執行緒；所有事情都寫進一張事件表 |
| 網頁 | `web/`：TypeScript（strict）、React、Vite、Biome、Vitest、Playwright（用系統的 Chromium／Chrome，`web/playwright.config.ts` 依序找 `/usr/bin/chromium`、`chromium-browser`、`google-chrome`、`google-chrome-stable` 和 Mac 的 App，找不到就報錯列出找過哪裡；不下載瀏覽器）；建置後包進執行檔 |
| 套件 | npm，`package.json` 寫**確定版本**（不要 `^`、`~`）；裝新套件要在紀錄的「決定」寫為什麼 |
| 執行檔 | 一個 `anybot`，只收 `--data`；子指令只有 `join`、`reset-password` |
| 設定 | **不准讀環境變數**（clippy 會擋 `std::env::var*`）；所有設定都在資料庫，從 `core` 的設定清單讀 |

## 四、絕對規則

1. 不 push、不建遠端 repo。不准改 git 歷史（rebase、amend、任何形式的 reset 包括 --soft、squash；commit 錯了就再 commit 一次修正）。不准 `--no-verify`，也不准用 `git commit-tree`、`update-ref` 這類方法做出沒經過檢查的 commit（測試用的也不行）。**被權限系統擋下的動作，不准換個方法繞過去**：停下來，在紀錄和回報裡寫清楚被擋了什麼。
2. 不准用 `pkill`、`killall` 按名字殺程式；只能用 PID 結束自己開的程式。停掉這個 repo 跑起來的服務用 `make stop`。**等背景工作用工具的背景執行（跑完會通知），不准寫 `while pgrep -f …; do sleep; done`、`until [ -f … ]` 這類輪詢迴圈**：`pgrep -f` 會連別的 worktree、甚至迴圈自己都算進去，永遠等不完（12-03 留下十幾個等了兩小時的殼）。
3. 不准動這台電腦上 Docker 裡已經在跑的東西。
4. 暫存檔放 `target/`，不寫 `/tmp`。
5. 不准把金鑰、帳號、個人資料放進 repo。
6. 不准在程式碼裡關掉檢查（`#[allow`、`#[expect`、`biome-ignore`、`@ts-ignore`、`@ts-expect-error`）：改程式讓它過。
7. 規格沒寫、舊版也看不出來的行為，不要猜：票設 1，寫進「卡住」。
8. **測試以真的為主（使用者 12-05：「全部測試都用真的，用模擬的總有點差」，#585）**：
   - **模型**：打 husky（`http://100.64.0.5:8880/v1`，OpenAI 相容，模型 `husky`／`kleekai`／`malamute`，都不收圖片）。網址和金鑰只從 `~/.config/anybot-dev/husky.url`、`husky.key` 讀（測試和 e2e 用；**不准**寫進 repo、日誌、截圖、測試輸出）。**要看圖片的**（截圖、圖片附件）打 Grok：`grok-4.20-0309-non-reasoning`，網址和金鑰在 `~/.config/anybot-dev/xai.url`、`xai.key`（要錢：只在需要圖片時用、步數設上限，不進 check-all，見下面「要花錢的」）。其他雲端 API 和真金鑰仍要先問使用者。
   - **外接 Agent**：真的 `claude`、`codex`、`gemini`（用使用者的帳號額度：選最便宜的模型、每家只跑少量短的一輪）。
   - **螢幕**：ai 這台（就是開發這台）的真桌面、Mac 手腳 100.64.0.2；螢幕相關的票要通過「真桌面情境評測」（`target/computer-eval/` 的報告，每個情境都要真的做成）才算完成。真桌面同一時間只一個（`flock target/real-desktop.lock`）；用之前先 `notify-send`，跑完關掉自己開的視窗，不碰使用者原本開著的視窗和帳號。
   - **瀏覽器**：真的 Chromium、公開網站；不登入使用者的帳號、不解驗證碼、不偽裝。
   - **還用假的只有**：真的做不出來的情況（服務 500、逾時、額度用完、斷線、怪格式），和 commit 前的靜態檢查。不碰系統 keyring，在資料夾放 `master.key`。
   - **命名和入口**：免費的真測試（husky、真桌面、真瀏覽器）函式名以 `real_` 開頭並標 `#[ignore]`，`make check-all` 會跑：`cargo test --workspace -- --ignored '::real_' --skip real_desktop_`，真桌面的 `real_desktop_*`（`crates/screen/tests/computer_eval`）走 `make real-desktop`（`scripts/real-desktop.sh`：notify-send ＋ `flock target/real-desktop.lock`）。
   - **要花錢的不進平常的檢查**（使用者 12-05：「打錢的模型一般不納入常規測試，我說要的時候再跑腳本」）：Grok（`paid_xai_*`、`paid_desktop_*_by_grok_*`、e2e 標題帶 `@paid`）和用使用者帳號額度的外接 Agent（`paid_acp_*`，`crates/provider/tests/real_acp.rs`）只在使用者說要時跑 `make paid`（`scripts/paid-tests.sh [rust|acp|desktop|e2e]`）。Grok 的圖要至少 512 像素。
   - 碰真東西的測試在 `make check-all` 一律跑（壞了就是壞了，不跳過）；平常 `cargo test` 不需要它們時標 `#[ignore]` 並由 check-all 用 `--include-ignored` 跑。拿不到 husky 或真桌面時要明確失敗、說原因，不准默默改用假的。
9. 不准自己加新的關卡，也不准自己開新的頂層資料夾；覺得需要就交回監督者。
10. 不准用裸的 `npx <工具>` 叫專案的工具（biome、vitest、tsc、playwright）：沒裝 `web/node_modules` 時，npx 會從網路下載同名的無關套件來執行。新的 worktree 用 `scripts/worktree.sh` 開（會連好或裝好 `web/node_modules`），之後用 `npm run …` 或 `npm exec --no -- <工具>`。
11. 複製到剪貼簿一律用 `web/src/lib/clipboard.ts` 的 `copyText()`：使用者用 `http://區網IP:7700` 打開，瀏覽器在非 https 不給 `navigator.clipboard`。同樣的限制也擋 service worker、安裝成 App、系統通知：這些功能都要在 http 時顯示「請打開 https」，不能假設一定是 https（#246～#248）。
12. **程式裡不放顯示用的中文（i18n，#256）**：畫面上的字一律寫在 `web/src/i18n/zh-TW.ts`（英文在 `en.ts`，兩份 key 一樣，型別會檢查），程式裡用 `t("區.名")`／`useT()`。伺服器給畫面的訊息改成「代碼＋參數」由網頁翻（錯誤是 `{error, code, params}`、存進資料庫或串流的訊息是 `@i18n:{"code":…,"params":…}`，網頁用 `lib/codedText.ts` 翻）；伺服器自己排版的字（推播、設定標籤、Bot 範本）寫在 `crates/core/src/catalog/`。`node scripts/check-i18n.mjs`（在 `make check-fast` 裡）會擋：`web/src` 和 `crates/*/src` 裡除了 `web/src/i18n/`、伺服器目錄、送給模型的提示詞檔（`scripts/check-i18n.mjs` 的 `MODEL`，新增要在那裡登記）以外，任何一行有中文都不過，沒有允許清單。日誌和命令列訊息寫英文。註解、測試不算。
13. **修 bug 一定附測試，能寫成屬性的寫成屬性測試**（使用者 12-10：「防護網要加入規則，以後開發也要依照這些規則繼續開發」，#689）：這個測試要**先在修之前的程式上失敗、修之後通過**，紀錄的「驗證」寫兩次的結果。錯的是「某一類輸入」（字串、數字範圍、順序、時間、編碼…）就用屬性測試（Rust 用 `proptest`、網頁用 `fast-check`，只加在用到的 crate／`web` 的 devDependencies），不要只寫剛好那一個例子。proptest 找到的反例存在 `proptest-regressions/`，**一起 commit**（之後每次都會重跑）；平常 `cargo test` 跑預設次數，`make check-all` 設 `PROPTEST_CASES=1024` 跑多次。commit 訊息開頭是「修正」或帶「修正：」時，`scripts/commit-msg`（`make hooks` 裝）要求暫存的檔案裡有測試檔，沒有就擋；只改文件、設定的修正用「文件：」「設定：」開頭。
14. **系統的不變量寫在 `docs/INVARIANTS.md`**（#690）：每條 `INV-<區>-<n>` 一句白話＋在哪裡成立，至少一個屬性或狀態機測試用註解 `// INV-<區>-<n>` 點名它（`scripts/check-invariants.mjs` 擋）。新功能或改動帶出新的「一定成立」的規則，同一個 commit 加一條並附測試；改到既有的不變量，要先改文件說為什麼，不准只改程式讓測試過。找到反例：一條一個 commit 修掉，反例留在測試裡。

## 五、關卡（全部列在這裡，機器會擋的）

`make hooks` 裝好後，**每次 commit 前自動跑 `make check-fast`**（`scripts/pre-commit`），沒過就 commit 不進去。**只跑這次動到的部分**（`scripts/changed.mjs`：commit 時看暫存的檔案，手動跑時看和 main 的差異加未追蹤檔）：**只有靜態檢查，不跑任何測試**（2026-12-04 使用者：開發要快，測試集中到最後一次）：動到的 crate 和依賴它們的 crate 跑 fmt、clippy；沒動到 Rust 就完全不跑 Rust；網頁只對動到的檔跑 biome，tsc 和設計值整個跑；檔案長度、i18n、測試、依賴方向幾毫秒，永遠整個跑。**看不出動到什麼**（沒有 git、找不到 main）、動到 `Cargo.toml`／`Cargo.lock`／`package-lock.json`／各種設定檔／`scripts/`／`Makefile`、或有檔案不在已知的 crate 裡，就**整個專案跑靜態檢查**（例外：檢查自己讀的資料檔 `scripts/fr-scope.json`、`test-allow.json`、`deps-allowed.json`、`coverage-floor.json`、`prompt-budget.json`、`web/scripts/ui-allow.json` 只跑讀它們的那道檢查，那幾道本來就整個跑）（`make check-static`），不會默默跳過。

| 關卡 | 規則 | 設定在哪 |
|---|---|---|
| 檔案長度 | `.rs`、`.ts`、`.tsx` 每個檔案最多 **500 行**（含測試檔） | `Makefile` 的 `file-size` |
| 格式 | rustfmt：edition 2024、Unix 換行、欄位簡寫、`?` 簡寫 | `rustfmt.toml` |
| clippy | `-D warnings`，`clippy::all` 全開 | `Cargo.toml` `[workspace.lints]` |
| clippy 挑選的規則 | 從 pedantic／nursery 挑的 `redundant_clone`、`needless_pass_by_value`、`semicolon_if_nothing_returned`、`implicit_clone`、`manual_let_else`、`match_same_arms`、`unnested_or_patterns`、`cloned_instead_of_copied`、`uninlined_format_args`、`items_after_statements`、`unused_async`（整組 pedantic 太吵，不開；要加規則先量警告數、能修完再開） | `Cargo.toml` `[workspace.lints.clippy]` |
| 函式長度 | 每個函式最多 **80 行**（`too_many_lines`） | `clippy.toml` |
| 複雜度 | 認知複雜度最多 **20**（`cognitive_complexity`） | `clippy.toml` |
| 禁止 | `unwrap`、`expect`、`panic!`、`dbg!`、`todo!`、`unimplemented!`；測試裡可以用前三個 | `Cargo.toml`、`clippy.toml` |
| 禁止 | `#[allow]` 屬性（`allow_attributes`）、`unsafe`（`forbid`）、`mod.rs`（`mod_module_files`） | `Cargo.toml` |
| 禁止 | `std::env::var`、`var_os`、`vars` | `clippy.toml` `disallowed-methods` |
| Rust 測試 | `cargo test --workspace` 全過 | `Makefile` |
| 依賴方向 | crate 之間只能照第九節「依賴方向」依賴（只看一般依賴，不看 dev-dependencies）；多一條邊就擋。改依賴方向要同一次改 `scripts/deps-allowed.json` 和第九節那行字 | `scripts/check-deps.mjs`、`scripts/deps-allowed.json` |
| 迴圈核心大小 | `turn/machine.rs`＋`turn.rs` 合計最多 **500 行**（`wc -l`，含註解；NFR-loop-7）；超過就照職責拆成 `turn/<零件>.rs`，不准改算法。檔案清單和上限只寫在腳本裡 | `scripts/check-loop-core.mjs` |
| 固定提示詞預算 | 每個 Bot 每輪都讀的固定字（系統提示詞＋工具清單，用專案自己的 token 估算）不超過預算檔的數字；預算只能降，比 main 高就擋：要把提示詞寫短，不准調高；唯一的例外是使用者自己決定調高，要在預算檔的 `raises` 記一筆（key、from、to、on、by、why），紀錄只能加不能改 | `scripts/prompt-budget.json`（測試 `the_fixed_prompt_of_a_new_bot_stays_under_its_budget`、`the_length_bar_reports_percent_and_limits` 量）、`scripts/check-prompt-budget.mjs` |
| 模組要有測試 | `crates/*/src` 裡超過 80 行、有函式的檔案，要有自己的 `#[cfg(test)]`、`名稱/tests.rs`／`名稱_tests.rs`，或 `crates/<c>/tests/` 裡有檔案提到它；舊的例外逐檔列在允許清單，只能減少（有了測試就要從清單刪掉） | `scripts/check-tests.mjs`、`scripts/test-allow.json` |
| 網頁型別 | `tsc --noEmit`：strict、不准有沒用到的變數和參數 | `web/tsconfig.json` |
| 網頁 lint | `biome check --error-on-warnings .`：Biome 建議規則全開、2 格空白縮排，警告也當錯誤 | `web/biome.json` |
| 網頁測試 | `vitest run` 全過 | `web/package.json` |
| 畫面規則（設計值） | `web/src` 裡不准新增：寫死的顏色（十六進位、`rgb(`）、`border-radius: 〇px`、不是 `var(--fs-*)` 的 `font-size`、不是 400／600 的 `font-weight`、`padding`／`margin`／`gap` 的 px（`0`、`1px`、`2px` 除外）；`features/` 裡不准直接寫 `<button`／`<select`／`<details`／`<textarea`／`<input`（`type="file"`、`hidden` 除外）；路由頁面（`features/*/…Page.tsx`）要用 `ui/Page`；`ui/` 匯出的元件要出現在 `#/design`（`ui/Design*.tsx`）。舊的例外逐檔列在允許清單，數量只能減少，新檔案一律 0（`docs/UI.md` 第十節） | `web/scripts/check-ui.mjs`（計數在 `checkUi.mjs`）、`web/scripts/ui-allow.json` |
| 文件連結 | `cargo doc --workspace --no-deps`，警告當錯誤：壞掉的 `[`型別`]` 連結、連到私有項目都不過（只在 `make check`） | `Makefile` 的 `check`（`RUSTDOCFLAGS="-D warnings"`） |
| doctest | `cargo test --doc --workspace` 全過（只在 `make check`） | `Makefile` 的 `check` |
| 沒用到的依賴 | 每個 crate 的 `[dependencies]` 每一項，要在自己的 `src`、`tests` 找得到 `名稱::`、`use 名稱`、`extern crate 名稱` 或 `#[名稱`（`-` 當 `_`）；多的要刪（只在 `make check`） | `scripts/check-unused-deps.mjs` |
| 每條 FR 對到測試 | 規格頁 01～05、09～12、15、16、20、21 上排在 M0～M2.5 的每條 FR／NFR，至少一個測試用註解點名它（例如 `// FR-gate-16`，標在真的證明它的測試旁邊）；還沒有測試的逐條寫原因放 `untested`，只能減少；排到後面里程碑的放 `later`。規格頁的編號用 `python3 -I scripts/fr-scope.py` 更新（只在 `make check`） | `scripts/check-fr.mjs`、`scripts/fr-scope.json` |
| 修 bug 附測試 | commit 訊息開頭「修正」或帶「修正：」，暫存的檔案裡要有測試檔（`*_tests.rs`、`tests.rs`、`crates/*/tests/`、`*.test.ts(x)`、`web/e2e/*.spec.ts`、`proptest-regressions/`）；合併不查（第四節 13） | `scripts/commit-msg`（`make hooks` 裝） |
| 不變量有測試 | `docs/INVARIANTS.md` 的每條 `INV-<區>-<n>` 至少一個測試用註解點名；測試點名了文件沒有的編號也擋（第四節 14） | `scripts/check-invariants.mjs` |
| 覆蓋率 | 每個 crate 的 `src`（不算 `bin/fake_*`、開發工具 `bin/gen_types.rs`、`test_support`、`tests.rs`／`*_tests.rs`，以及只能連真桌面的 `screen/src/wlr.rs`（含 `wlr/`）、`portal.rs`（含 `portal/`）、`wlr_shot.rs`、`mac_shot.rs`、`x11.rs`（含 `x11/`）、`desktop.rs`、`atspi.rs`（連真桌面的無障礙匯流排）、`xvfb_desk.rs`（起真的 Xvfb；它的設定檔邏輯在 `xvfb_desk/bus.rs` 照算）：靠 `real_screen.rs`、`real_look.rs`、`computer_eval` 手動跑，使用者 12-04；和只能載 Cisco 現成程式的 `stream/src/encoder.rs`：靠 `real_encoder` 手動跑）和 `web/src`（不算 `i18n/`、`main.tsx`）**各自**行覆蓋率 ≥ 95%（使用者 12-24 同意，原本 85%），而且不低於棘輪檔的值；棘輪只能升（跑一次自動升到量到的值少 1 點，比 main 低就擋）（只在 `make check-all`） | `scripts/coverage.sh`、`scripts/check-coverage.mjs`、`scripts/coverage-floor.json` |

**全部頁面截圖**（`web/e2e/pages.spec.ts`，使用者 12-03 授權新增）：每個路由在 1440×900 和 390×844 各拍一張到 `target/screens/pages/`（外加 `overview.png` 總覽），並檢查沒有橫向捲動；改了頁面骨架、`ui/`、管理／檔案／任務就會跑它；審核時拿來並排比欄寬、頁首、卡片。

**完整檢查用最低優先權跑**（12-17：`make check-all` 時 store 的測試吃光核心和磁碟寫入，同一台上的正式主機有請求等了近 20 秒）：`make check`、`check-full`、`check-all`、`coverage` 一開始用 `scripts/lowprio.sh` 把 make 自己降到 nice 19、ionice 閒置（沒有 ionice 的系統，例如 Mac，只降 CPU），之後起的所有程式都繼承，包括 e2e 和真桌面；沒有別的工作搶時它跟平常一樣快。`check-fast` 不降（commit 前要快）。你自己手動跑的 cargo／npm 長指令，在正式主機同一台上時也前面加 `nice -n 19 ionice -c3`。

**不在 commit 關卡裡**（2026-12-04 使用者定：檢查集中在最後一次）：單元測試由寫的人跑自己改到的；e2e 做票時只跑自己那一個規格。**一批票都合進 main 之後、交驗收前，在 main 上只跑一次** `make check-all`（壞了就修、修完再跑那一次失敗的部分，不重跑全部）：完整 `make check`（全部關卡加文件連結、doctest、沒用到的依賴）、全套 e2e（Playwright 全部規格，自己起一個暫時的伺服器，跑完用 PID 收掉；`scripts/e2e.sh` 有全機共用的鎖，同一時間只跑一個 e2e，其他的排隊）、覆蓋率（`make coverage`，見上表）。

**GitHub 上的自動檢查**（使用者 12-24 同意新增）：`.github/workflows/check.yml`，每個 PR 和合併後的 main 跑四件事：靜態關卡（`make check-static` 加沒用到的依賴、每條 FR 對到測試）、`cargo test --workspace`、vitest、全套 e2e（分兩半同時跑）。GitHub 連不到 husky，所以設 `E2E_NO_MODEL=1`：要 husky 的 e2e 在那裡列為「略過」，只有這個工作流可以設；自己電腦上拿不到 husky 仍然要失敗。它不取代 `make check-all`（husky、真桌面、覆蓋率只有那裡跑）。

**e2e 共用狀態檢查**（#438，監督者決定）：全套 e2e 共用一個伺服器和一份資料，`web/e2e/stateGuard.reporter.ts`（`playwright.config.ts` 的第二個 reporter）在每個 spec 檔案結束時讀共用預設、系統設定、秘密、技能，跟上一個檔案結束時比；不一樣就印出「哪個檔案改了什麼」並讓整次 e2e 失敗。spec 改了共用的東西要在 `afterAll`／`finally` 改回來，或只用自己建的 Bot；自己大量建的 Bot 要在 `afterEach` 刪掉。

**現在不開、之後由使用者決定**：完整的 OpenAPI、手機多情境端對端測試。發佈流程 12-24 開了（使用者：「要非常簡單就可以使用」）：`.github/workflows/release.yml`，只有手動按才發佈，改到打包的 PR 會先打包試裝；怎麼發佈和三個系統（Mac、Windows、Linux）怎麼安裝見 `docs/INSTALL.md`。

**完成**的定義：check-fast 綠；自己改到的測試和自己的 e2e 規格綠（整批交驗收前 main 上 `make check-all` 綠一次）；票上每條驗收都有對應的測試而且通過；「親手試」自己跑過；有畫面的票附上截圖而且跟設計圖對過（第十節）。

**親手試用真資料的複本**：有畫面或碰真資料的票，用 `scripts/try-real.sh start` 在使用者資料的複本上（排程關掉、對外的通道拿掉、不碰使用者正在用的那一份）親手試一次並截圖，試完 `scripts/try-real.sh stop`。

**效能的結論**（票上說「變快」「省記憶體」這類）：改之前先量一次、改之後用同一個方法再量，兩個數字都寫進紀錄的「驗證」。結論只能是「變快／變慢／量不出差別／不確定」四種之一，並寫量法的限制（量了幾次、資料多大、在哪台）。只有改之後的數字不算。

**過夜或長時間自己做的工作**：開工前把這三樣寫進票（或 `docs/LEANTIME-PENDING.md`）：①怎樣算完成，要能檢查（指令、測試、截圖），不能是「做好一點」；②決定紀錄，邊做邊寫在同一個地方；③卡住的出口：同一件事試了兩種修法都不行，先寫下兩次共同的假設並直接驗證它；真的卡住超過一小時就停下來寫原因，做別的，不要硬做。

## 六、常用指令

| 指令 | 做什麼 |
|---|---|
| `make hooks` | clone 後跑一次，裝 commit 前的檢查（pre-commit）和修 bug 附測試的檢查（commit-msg） |
| `make check-fast` | 第五節的靜態關卡（不跑測試），**只跑動到的部分**（看不出來就整個專案跑 `make check-static`） |
| `make check-full` | 靜態關卡加全部單元測試（Rust、vitest），整個專案全跑（不看動到什麼） |
| `make check` | check-full，再加文件連結、doctest、沒用到的依賴、每條 FR 對到測試（單獨跑文件：`RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`） |
| `cargo test -p <套件> <名稱>` | 只跑相關的測試（平常用這個） |
| `./scripts/e2e.sh <規格>` | 只跑一個 e2e 規格（做票時用這個；`make e2e-changed` 不再用） |
| `make check-all` | 完整 check ＋ 全套 e2e ＋ 覆蓋率（一批票合進 main 後只跑一次，交驗收前） |
| `make e2e` 或 `./scripts/e2e.sh <spec>` | 端對端；截圖在 `target/screens/`，失敗的紀錄在 `target/e2e-results/` |
| `make run` | 建網頁 + 用 `target/dev-data` 起伺服器 |
| `scripts/worktree.sh <名稱>`／`--remove <名稱>` | 開／收平行開發用的 worktree（`target/wt/<名稱>`，共用 `web/node_modules`，不共用 Rust `target/`） |
| `scripts/build-jobs.sh --json` | 依這台電腦的 nproc／cgroup CPU quota／RAM 算 cargo 最快 jobs（`min(..., 32)`，`--eval` 給 `export CARGO_BUILD_JOBS`） |
| `scripts/clean-scratch.sh` | 清掉 `target/` 裡超過一天的測試殘留（`*-tests/*`、`tmp/*`、`test-tmp`、`e2e-*/`），`target/debug/incremental` 超過 20GB 時直接刪（使用者 12-11：「硬碟沒空間就砍」；12-17 硬碟在檢查中途滿了，門檻 40 降到 20；10GB 起提示）；`make check-all` 和 `e2e.sh` 結束時自動跑。測試自己的暫存資料夾用 `anybot_store::scratch`（store 的 test-support 功能）：測試結束就刪，失敗的保留最新 5 個 |
| `scripts/try-real.sh start [--port 7790] [--bin <anybot>]`／`status`／`stop` | 在真資料的複本上試：把正式主機的資料夾（`~/.local/share/anybot`，只讀）複製到 `target/try-real/data`，關掉定時、接著跑的對話、webhook、推播、指令金鑰和網站登入、外接 MCP、自動備份，只聽 127.0.0.1，密碼在 `target/try-real/password`；用 `target/release/anybot`（沒有就 `make release`）。登入：`node scripts/try-real-login.mjs`（Playwright 用它匯出的 `tryRealLogin(context)`） |
| `make stop`（`-n` 只列出不停） | 停掉這個 repo 的 `target/` 底下跑起來的所有程式 |
| `make perf` | store 的效能測試（release，`--ignored`） |

## 七、模型分工

- **監督者（Opus）**：寫切片設計、拆子任務、審核每一張票、處理卡住的情況、改規格頁。
- **實作（Sonnet）**：照子任務描述寫程式和測試。描述已經寫清楚的，不需要再重新設計。
- **雜事（Haiku）**：純機械性的工作，例如格式、改名、搜尋、整理輸出。
- 遇到描述沒寫到的設計問題，不要自己決定：交回監督者。

## 八、紀錄和 commit 的格式

子任務描述（繁體中文，短，HTML）：
```
<p><b>改了</b>：檔案清單</p>
<p><b>決定</b>：這一步做的設計決定和原因；跟設計不一樣的地方要標出來</p>
<p><b>舊版對照</b>：參考了舊版哪些檔案、函式；哪裡刻意不照舊版</p>
<p><b>驗證</b>：跑了什麼，結果的最後 5 行以內；要附證據（截圖、真的輸出、存進去再讀出來的值），「編譯過了」不算</p>
<p><b>commit</b>：hash</p>
```

commit 訊息：一行繁體中文，`M<里程碑>-<切片>.<子任務>：做了什麼`，例如 `M1-10.2：群組聊天的一輪（發言者、@點名、交棒上限）`。審核後的修正寫 `M1-10.3 修正：…`。最後加系統要求的署名行。

## 九、資料夾結構和寫法（一定要照做）

```
crates/
  core/      型別、設定清單、需要的東西清單（needs）、權限模式、沙盒規則和 glob。不做任何 IO，不依賴其他 crate
  store/     唯一碰 SQL 的地方
    migrations/NNNN_名稱.sql   四位數編號，一版一檔，只往前；已經 commit 的不准改；`db/migrate.rs` 的清單照「合進 main 的先後」只往後加（不照編號插隊，資料庫版本是清單的第幾個）
    src/db/                    開檔、遷移、唯一寫入者
    src/<領域>.rs              一個領域一個檔：events、settings、auth、providers、groups…
  tools/     工具介面：Tool、Gate、ToolContext、Toolbox、paths（gate 和檔案工具共用的路徑解析、工作資料夾、AnyBot 資料夾）、Permit（PermitCheck：會動手的工具執行前驗 gate 簽的憑證）、Wraps（包在別的工具外面的工具都實作它，方法只轉交一次）、internal_ip（連外前擋內部位址）、Sandbox／Hide／Closed、needs（照 core 的清單檢查這台）、now／wait；test-support 功能開關給後面的 crate 的測試用
  sandbox/   指令沙盒：Landlock、sandbox-exec、launcher（`anybot __anybot_sandbox`）；關在專案裡、沒有網路的跑法（Linux，seccomp）
  gate/      權限閘：規則判斷、核准卡、permit 簽章、哪些指令關在專案裡就不用問（boxed）
  skills/    技能：技能庫（資料庫是正本，資料夾只當 cache）、內建 9 個（設計 Bot 只給有「管理 AnyBot」的 Bot）、use_skill、提示詞裡的技能清單（PromptContext）、檔案格式與上限檢查、待安裝和確認卡、上傳 zip／資料夾、GitHub／網址安裝、市集、做完一件事回頭看提議存成技能（learn）、使用者示範的步驟寫成技能（show）
  files/     檔案和指令工具：read/edit/list/search/shell/terminal/send_file、read_result、activity_search；`keep/` 記下專案的樣子（看改動、退回），`repo/` 用使用者自己的 git 和 `gh` 做「另開一份、commit、開 PR、從 GitHub 抓專案」，也借一份專案給分身改、再放回來（`lend.rs`）
  browser/   瀏覽器工具：browser（最小 CDP 用戶端、Chromium 啟動、設定檔、17 種動作、每次換網址過權限閘；使用者開放時接上他自己的 Chrome）、web_fetch
  stream/    螢幕即時畫面：縮圖轉 I420、Cisco openh264 編碼（執行時下載、釘 sha256）、一個畫面一個編碼器大家共用、str0m WebRTC 傳給瀏覽器；只依賴 tools，畫面和 socket 由 server／手腳交給它
  screen/    螢幕操作：computer 工具（截圖、元件編號每個 Bot 一份、點擊打字按鍵）、遮蔽卡號驗證碼、底層介面 Backend 和假螢幕；只依賴 tools／store，底層由 server／手腳交給它
  machine/   多機：機器（主機和手腳）、配對、TLS 指紋、心跳、連線協定、遠端執行器（`anybot join` 的手腳那一端）、use_machine；只依賴 tools／store／core，手腳用的工具由 server 交給它
  mcp/       外接 MCP 伺服器（MCP 用戶端）：用官方 Rust SDK `rmcp` 連使用者接上的伺服器（子行程 stdio 或 streamable HTTP），每個伺服器一條連線（第一次要用才連、斷了重連、工具清單跟著 `tools/list_changed` 更新）、`mcp__<伺服器>__<工具>` 工具、秘密連線時才經 `Secrets` 打開（金鑰庫在 server）；登入（OAuth）和憑證續期（`sign_in.rs`）；是 tools 的 `ToolSource`；MCP Apps（`io.modelcontextprotocol/ui`）：讀工具的 `_meta.ui`、只給畫面叫的工具不給 Bot、畫面要的頁面和工具呼叫（網頁在 `web/src/ui/mcpApp/`）；只依賴 tools／store／core，由 server 接起來
  flows/     工作流：圖（卡片、連線、註解）和規則、執行引擎（分支同時跑、匯合、條件、等你確認、排隊、中斷後接著跑）、定時（時間規則、背景工作表 jobs、錯過、暫停、連續失敗自動暫停）；workflow 工具（Bot 做、看、改、跑、刪工作流，改到的卡片寫進 flow.changed）；Bot 和模型由 server 透過 `Hands` 交給它；只依賴 tools／store／core
  update/    更新：發行清單（latest.json＋Ed25519 簽章，公鑰編進程式）、版本比較、從更新來源下載並核對 sha256、驗過才試跑、換掉執行檔、更新中／失敗的標記、sign-release 工具；不依賴其他 crate，server 用它（主機和手腳），screen、stream 用它的下載核對（`fetch_pinned`）
  embed/     記憶的內建嵌入模型：Embedder 介面的本機實作（tract 跑 ONNX、tokenizers），模型第一次用到時用 update 的下載核對（`fetch_pinned`）抓（釘版本＋sha256）；只依賴 tools／update
  memory/    記憶：筆記切段、全文搜尋（OpenCC＋兩字一組）、recall/remember/update_note/forget、背景整理（curate）和每日日誌
  agent/     對話引擎：討論串投影、組 prompt、跑一輪（串流、停止、後備模型、插話、群組）
  provider/  模型服務（含記憶換用遠端嵌入模型的 `RemoteEmbed`：Ollama `/api/embed`、OpenAI 相容 `/embeddings`；`Embedder` 介面由 server 的 `memory_embed.rs` 實作，借用已存的服務，金鑰不另存）
    src/<協定>/                openai/、anthropic/、acp/，各自一個資料夾
    src/bin/fake_acp_agent.rs  測試用的假外接 Agent
    tests/fixtures/            錄好的回應
  server/    HTTP
    src/auth/                  密碼、鎖定、session、裝置、登入檢查
    src/api/<資源>.rs          一個資源一個檔；路由集中在 api.rs
  app/       執行檔：只負責參數、開資料夾、把各模組接起來
web/src/
  lib/       共用的非畫面程式：api、router、事件串流、plainText
  ui/        共用的畫面元件（Segmented、markdown/、AgentCards…）
  theme/  avatar/
  features/<功能>/   一個功能一個資料夾，元件、css、測試放在一起
web/e2e/<功能>.spec.ts   共用的登入等輔助在 helpers.ts
desktop/     桌面殼（Tauri 2，M6-6）：自己一個 cargo workspace（不在 crates/*，主程式的建置、clippy、覆蓋率不拉進 Tauri），打開主機網站；`make desktop` 建置，主機程式 `anybot-host` 放在殼旁邊，這台沒有 AnyBot 在跑時殼自己啟動它（使用者 12-06：桌面版不用連別台也能用）
  src/catalog/               殼自己的字（設定小頁、系統匣），zh-TW／en
.github/workflows/check.yml    每個 PR 自動跑的檢查（第五節）
.github/workflows/release.yml  在 Mac、Windows、Linux 打包、試裝、發佈成 GitHub Release
scripts/     建置、測試、停止用的腳本；leantime.py 改看板和 wiki
docs/        給 agent 看的規範（SUPERVISOR.md）、畫面規則（UI.md）和架構說明（ARCHITECTURE.md）
```

**依賴方向**（只能往下）：`app` → `server` → `agent`、`gate`、`files`、`browser`、`screen`、`stream`、`memory`、`sandbox`、`skills`、`machine`、`flows`、`mcp` → `tools` → `store` → `core`；`agent` 另外用 `provider`（→ `core`）；`server` 另外用 `update`（不依賴任何 crate）和 `embed`（→ `tools`、`update`）；`screen`、`stream`、`browser` 也用 `update` 的 `Stage`／`fetch_pinned`（釘好的螢幕底層、編碼器和 Chromium 的下載核對，同一套）。`agent`、`gate`、`files`、`browser`、`screen`、`stream`、`memory`、`sandbox`、`skills`、`machine`、`flows`、`mcp` 彼此不依賴，由 `server` 接起來；`store` 和 `provider` 互不依賴。新 crate 不准回頭依賴 `agent`、`server`。這行由 `scripts/deps-allowed.json` 照抄、`scripts/check-deps.mjs` 擋（改了要兩邊一起改）。網頁只透過 `lib/api` 打伺服器。

**結構規範（2026-12-02 使用者定的，之後每張票都照做；M2.5 把現在的程式整理到這個樣子）**
1. **一塊邊界清楚的功能自己一個 crate**：有自己的一組工具或介面、會被兩個以上的 crate 用到，或一個 crate 超過約 12,000 行，就拆出去。共用的介面（Tool、Gate、ToolContext…）放 `anybot-tools`，不做 IO 的純型別放 `core`。新 crate 只能往下依賴，**不准回頭依賴 `agent`、`server`**；不能有循環。
2. **檔案到 400 行就照職責拆**（500 是機器擋的硬上限，不要擠到上限才拆）。server 一個資源一個檔；網頁 `lib/api` 也是一個資源一個檔。
3. **有邏輯的模組要有自己的單元測試**（超過 80 行、有函式的檔案），只靠端對端間接測到不算。
4. **改結構要同一次 commit 改文件**：新增 crate、改依賴方向、加一個子系統，就一起改這一節的結構圖、`docs/ARCHITECTURE.md`（crate 圖、依賴方向、請求路徑）、`README.md`（資料夾地圖，有影響的話）、`scripts/deps-allowed.json`（依賴方向有改的話）。
5. **依賴只加在用到的 crate**，不要為了一個 crate 用的東西加到上層。
6. 不做：Miri（禁止 unsafe，沒有用）、整包 `clippy::pedantic`（只挑有用的規則逐條開）。

**Rust 的寫法**
- 模組有好幾個檔案時，用 `名稱.rs` 加上 `名稱/` 資料夾，不用 `mod.rs`。
- 每個檔案第一行寫 `//!`，用一句話說這個檔案負責什麼。
- 單元測試：短的放在同一個檔案的 `#[cfg(test)] mod tests`；長的放 `名稱/tests.rs`。跨模組或要起程序的測試放 `crates/<c>/tests/`。
- 測試用的假伺服器和共用輔助函式放 `src/test_support.rs`（加 `#[cfg(test)]`）；錄好的資料放 `tests/fixtures/`。
- SQL 只能出現在 `store`。HTTP 伺服器只在 `server`；對外連線（HTTP 用戶端、WebSocket）只在 `provider`、`browser`（CDP、web_fetch、下載釘好的 Chromium，經 `update` 的 `fetch_pinned`）、`skills`（從 GitHub、網址安裝）、`machine`（手腳連主機）、`mcp`（連使用者接上的 MCP 伺服器：本機子行程或使用者填的網址）、`screen`（第一次要用時下載螢幕操作的底層，經 `update` 的 `Stage`）、`stream`（下載 Cisco 的編碼器一次，經 `update` 的 `Stage`；WebRTC 的 UDP）和 `update`（只連使用者設定的更新來源）；使用者按「開 PR」「抓下來」時，`files` 的 `repo/` 會叫這台的 `git`、`gh` 連 GitHub；桌面殼 `desktop/` 只連使用者輸入的主機（試連、抓根憑證）。
- `desktop/` 守同樣的 Rust 規則（`Cargo.toml` 的 `[lints]` 照抄 `[workspace.lints]`，`clippy.toml`、`rustfmt.toml` 用根目錄的）：改到它時 check-fast 跑 `make desktop-check`（fmt、clippy），`make check` 另跑 `make desktop-test`；它不依賴 `crates/` 的任何 crate，介面一律是主機網頁，殼只有「輸入主機位址／改用這台電腦」一頁。
- 錯誤用每個 crate 自己的 `Error` 列舉（thiserror）；給人看的訊息用中文，寫在最靠近使用者的那一層。
- 檔案快到 500 行、函式快到 80 行：照職責拆成子模組，不要硬擠。

**網頁的寫法**
- 元件檔用大寫開頭（`ThemeCard.tsx`），其他檔案用小寫開頭（`api.ts`）。
- 測試檔放在被測的檔案旁邊（`x.test.ts`）。
- 一個功能資料夾不准 import 另一個功能資料夾裡的東西；兩邊都要用的，就搬到 `ui/` 或 `lib/`。
- 改了 Bot、分區、對話這類資料，其他開著的分頁要透過事件串流跟著更新，不要只改自己這一頁。
- 大的套件（mermaid 等）用動態 import 延後載入；字型只帶 woff2。

## 十、畫面規則

- **畫面的完整規則在 `docs/UI.md`，做任何畫面之前先讀它**（頁面範本、欄寬、卡片和列、按鈕分級、表單元件、字級和粗細、空／載入／錯誤狀態、用詞、做新畫面的步驟）。這一節是摘要；兩邊不一樣時以 `docs/UI.md` 為準。
- **每一頁都是四種範本之一**（清單頁、設定頁、對話頁、全畫面工具），用 `ui/Page`；中欄寬度全站只有一個 `--col`。`ui/` 沒有的元件先做進 `ui/`、上 `#/design`，功能資料夾裡不准做「差不多的」元件；功能的 CSS 只放版面，不放外觀。
- **版面照 wiki 19 的設計圖**；只有 Bot 頭像是像素風。圖示一律用 `lucide-react`，**不用 emoji**；顏色只能用 `theme/` 的 CSS 變數；設定越簡單越好。
- **新畫面只用 token 和共用元件**：間距 `--s1..--s4`（8/12/16/24）、圓角 `--r1`（按鈕、輸入）`--r2`（卡片）`--r3`（對話框）、字級 `--fs-*`、狀態色 `--st-*`；按鈕用 `ui/Button`、狀態用 `ui/StatusPill`、存檔結果用 `ui/toastStore` 的 `saving()`（成功顯示「已儲存」，失敗顯示「沒存上：原因　重試」）。所有 token 和元件的樣張在 `#/design`。字型是源泉圓體（`web/public/fonts/gensen/`，用 `scripts/make-fonts.sh` 重新產生）；Bot 回答的字型只改 `--font-answer`。
- **操作流程照舊版**：入口、選單文字、點的順序都照舊版 feature-map 的「使用者怎麼到」。不要自己發明新的對話框或流程；不得不改的地方寫進票。
- **Bot 的回覆要圖文並茂**：Markdown、程式碼高亮、表格、數學式、圖片、流程圖都要能正常顯示，不能是純文字。左欄預覽等只放文字的地方用 `plainText`。
- **彈出的東西（選單、挑選器、搜尋面板、@名單、提示框）一律用 `web/src/ui/usePlacement.ts` 擺位置**，不准自己用 CSS 的 `position: absolute; top/bottom/left/right` 去擺：它離視窗邊至少 12px、空間不夠就上下翻轉或往旁邊移、太高就在裡面捲，也不會蓋住打開它的東西。新增彈出元件時，要加進 `web/e2e/expand.spec.ts`（「全部展開」：桌面 1440×900 和手機 390×844 都要在視窗內、不蓋住入口）。間距只用 8／12／16／24px。
- 每張有畫面的票，e2e 要在 **1440×900** 拍截圖存到 `target/screens/`；審核時把截圖跟設計圖並排比：版面順序、間距、圖示、狀態都要一樣，不只看功能。

## 十一、審核

監督者審一次，最多兩輪。第二輪還有的問題，開新票、下一片再修，不擋這一次。

## 十二、省 token

- 先讀舊版 feature-map 那一區，再 grep 舊版程式碼，只打開相關的函式。
- 測試只跑相關的；e2e 只跑自己的規格。
- 輸出只貼最後幾行。不要重讀已經讀過的檔案；不要為了改幾行就整份重寫。
