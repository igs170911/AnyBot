# 系統的不變量（#690）

「不管怎麼用都一定成立」的規則。每條一個編號 `INV-<區>-<n>`（區用小寫英文，例如 `INV-event-1`），一句白話，加上在哪裡成立（檔案或函式）。

- 每條都要有一個屬性測試或狀態機測試，用註解 `// INV-<區>-<n>` 點名，標在真的證明它的測試旁邊；`scripts/check-invariants.mjs`（在 `make check-fast` 裡）會擋沒有測試的條目、和測試點名了但這裡沒有的編號。
- 新功能或改動帶出新的「一定成立」的規則：同一個 commit 在這裡加一條並附測試。
- 要改到既有的不變量：先改這裡、寫為什麼，不准只改程式讓測試過。
- 找到反例：一條一個 commit 修掉，反例留在測試裡（proptest 的存成 `proptest-regressions/` 一起 commit）。

## 清單
- **INV-sched-1**：規則算出的「下一次」一定在問的那一刻之後，已經觸發過的時間不會再給一次。在哪裡成立：`crates/flows/src/schedule.rs` 的 `Rule::next_in`。
- **INV-sched-2**：從兩次觸發之間的任何一刻問，答案都是後面那一次，不會跳過、也不會倒退（重啟或晚醒都一樣）。在哪裡成立：`crates/flows/src/schedule.rs` 的 `Rule::next_in`。
- **INV-sched-3**：一段時間的觸發次數等於把它切成兩段的次數相加，每個時間只出現一次。在哪裡成立：`crates/flows/src/schedule.rs` 的 `Rule::times`。
- **INV-sched-4**：每 N 分鐘、每 N 小時的兩次觸發剛好差 N 分鐘、N 小時，從設定那一刻算起。在哪裡成立：`crates/flows/src/schedule.rs` 的 `Rule::next_in`。
- **INV-sched-5**：每 N 天、每 N 週、每 N 個月（幾號超過月底就是月底；第幾個或最後一個星期幾）、每 N 年，只在規則寫的那幾天觸發。在哪裡成立：`crates/flows/src/schedule/days.rs` 的 `day_matches`。
- **INV-gate-1**：閘簽的憑證，拿來跑它簽的那一個呼叫（Bot、呼叫編號、工具、參數）一定通過，不管名稱和參數長什麼樣子。在哪裡成立：`crates/gate/src/permit.rs` 的 `Permits::issue`／`verify`。
- **INV-gate-2**：憑證不能拿去跑別的工具、同工具換參數，過期也不能用。在哪裡成立：`crates/gate/src/permit.rs` 的 `Permits::verify`。
- **INV-gate-3**：不是這個閘簽的字串（被改過一個字、別的閘簽的、亂寫的）一律當偽造，不通過。在哪裡成立：`crates/gate/src/permit.rs` 的 `Permits::verify`。
- **INV-glob-1**：`資料夾/**` 這種規則涵蓋那個資料夾和底下任何深度的路徑，不會誤中名字只是開頭一樣的旁邊資料夾（`.ssh` 對 `.sshx`）。在哪裡成立：`crates/core/src/sandbox.rs` 的 `glob_match`。
- **INV-glob-2**：沒有萬用字元的規則只比對到跟自己一模一樣的路徑。在哪裡成立：`crates/core/src/sandbox.rs` 的 `glob_match`。
- **INV-lang-1**：網頁的繁中和英文字典 key 一樣、`{名}` 空格一樣。在哪裡成立：`web/src/i18n/coverage.test.ts`。
- **INV-lang-2**：伺服器的字典同一個語言裡 key 不重複（不會被先找到的蓋掉），繁中和英文的 key、`{名}` 空格一樣。在哪裡成立：`crates/core/src/catalog.rs`。
- **INV-event-1**：事件的 seq 一個一個往上加，刪掉的 seq 也不會再用。在哪裡成立：`crates/store/src/events.rs` 的 `insert_in`（`AUTOINCREMENT`）。
- **INV-event-2**：同一個 `client_id` 再寫一次不會多一筆，回的是第一次的 seq。在哪裡成立：`crates/store/src/events.rs` 的 `insert_in`。
- **INV-event-3**：`read_since(seq, 上限)` 剛好是 seq 之後的事件，由舊到新，最多上限筆。在哪裡成立：`crates/store/src/events.rs` 的 `Db::read_since`。
- **INV-event-4**：事件寫了就不改不刪，只有一種例外：整段答案存好後，它的串流片段（`text.delta`）會被整理掉；其他種類的事件整理後完全一樣。在哪裡成立：`crates/store/src/tidy.rs` 的 `drop_chunks`。
- **INV-event-5**：很多工作同時寫事件，每筆拿到自己的 seq（只有一條寫入的執行緒），讀回來由小到大、一筆不少。在哪裡成立：`crates/store/src/db/writer.rs`。
- **INV-mem-1**：筆記每次改的內容都留著成一個版本（跟上一版一樣就不重複記），最新版就是現在的內容。在哪裡成立：`crates/store/src/memory.rs` 的 `save_in`。
- **INV-mem-2**：刪掉的筆記只出現在「最近刪除」，還原後整個回到原來的樣子（內容和全部版本）。在哪裡成立：`crates/store/src/memory.rs` 的 `memory_delete`、`memory_restore`。
- **INV-mem-3**：Bot 只看得到自己的筆記和「給所有 Bot」的筆記，看不到別的 Bot 的（列表和每輪固定放進提示詞的都是）。在哪裡成立：`crates/store/src/memory/query.rs` 的 `VISIBLE`。
- **INV-mem-4**：清除（purge）只拿掉已經刪除的筆記，活的筆記和它們的版本不動。在哪裡成立：`crates/store/src/memory.rs` 的 `memory_purge`。
- **INV-purge-4**：刪掉的 Bot 在 30 天內都能還原，過了清掉之後就還原不了。在哪裡成立：`crates/store/src/bots/purge.rs`、`crates/store/src/bots.rs` 的 `restore_bot`。
- **INV-purge-5**：清除只拿掉刪除超過 30 天的 Bot；沒刪的和 30 天內的 Bot 清單不變。在哪裡成立：`crates/store/src/bots/purge.rs` 的 `purge`。
- **INV-migr-1**：資料庫版本 N 就是清單前 N 步跑過；從任何一版接著升級，結果的資料表結構跟全新的一模一樣。在哪裡成立：`crates/store/src/db/migrate.rs` 的 `migrate`。
- **INV-migr-2**：遷移清單只往後加，已經出貨的步驟順序不變（版本號就是清單的第幾個）。在哪裡成立：`crates/store/src/db/migrate.rs` 的 `MIGRATIONS`。
- **INV-migr-3**：`migrations/` 資料夾的每個檔案都在清單裡剛好一次，沒有檔案被漏掉。在哪裡成立：`crates/store/src/db/migrate.rs` 的 `MIGRATIONS`。
- **INV-purge-1**：備份清理一定留著最新的一份，留下的是原本的一部分（順序不變），最近 7 天每天最新的一份都在。在哪裡成立：`crates/store/src/backup/keep.rs` 的 `kept`。
- **INV-purge-2**：備份清理後，比最新那天舊的每天最多一份、每週最多一份、最多 4 週，總數有上限。在哪裡成立：`crates/store/src/backup/keep.rs` 的 `kept`。
- **INV-purge-3**：已經清理過的備份再清理一次不會再少。在哪裡成立：`crates/store/src/backup/keep.rs` 的 `kept`。
- **INV-event-6**：事件內容存進檔案（純文字或壓縮）再讀回來，跟寫進去的一字不差。在哪裡成立：`crates/store/src/pack.rs` 的 `stored`、`text`。
- **INV-event-7**：讀一個討論串的事件（`thread_history`、`thread_range`…）時，記在記憶體裡的那份跟直接從檔案讀的一字不差：中間不管加了、改了、刪了、搬了哪些事件都一樣。在哪裡成立：`crates/store/src/threads/log.rs` 的 `Logs::read`（`thread_rewrites` 的觸發器記下改過幾次）。
- **INV-event-8**：活動搜尋先用三字一組的索引（`event_search`）找可能的事件再逐筆比對，找到的任務跟逐筆讀每個事件內容找到的一樣（中間加了、改了、刪了事件也一樣）。在哪裡成立：`crates/store/src/tasks/list.rs` 的 `pieces`、`MATCH_FOUND`，`migrations/0075_event_search.sql`、`0079_search_one_update.sql` 的觸發器（改內容的刪和加要在同一個觸發器裡依序做：SQLite 同一種觸發器是新建的先跑）。
- **INV-event-9**：每小時整理拿來比上限的「提示詞和工具結果總大小」，永遠等於把它們的長度加起來（寫入、改內容、改種類、刪除之後都是）。在哪裡成立：`migrations/0076_detail_size.sql` 的觸發器、`crates/store/src/tidy.rs` 的 `detail_bytes`。
- **INV-event-10**：備份裡沒有活動搜尋的索引（`event_search`，可以從事件重建），從備份還原後打開時重建，找到的任務跟備份前一樣（存成文字和壓縮的內容都是），之後寫的事件也照樣進索引。在哪裡成立：`crates/store/src/search_index.rs` 的 `drop_from`（`backup.rs` 的 `snapshot`）、`rebuild_if_missing`（`Db::open`）。
- **INV-secret-1**：不管周圍是什麼字，秘密的值和它的 base64／網址編碼／JSON 跳脫寫法，過了過濾器都不會留下（文字和 JSON 都一樣）。在哪裡成立：`crates/store/src/secrets/redact.rs` 的 `Redactor`。
- **INV-path-1**：Bot 的工作資料夾名字不管用什麼字，都只是 `AnyBot` 底下一層普通資料夾，不會空、不會以點開頭、不會往上爬。在哪裡成立：`crates/tools/src/paths.rs` 的 `folder_name`。
- **INV-path-2**：模型寫的任何路徑，解出來的真實路徑一定是絕對路徑，沒有 `.` 或 `..`（閘和工具看到的是同一條）。在哪裡成立：`crates/tools/src/paths.rs` 的 `real_path`。
- **INV-path-3**：不往上爬（沒有 `..`）的相對路徑，解出來一定還在工作資料夾裡面。在哪裡成立：`crates/tools/src/paths.rs` 的 `real_path`、`inside`。
- **INV-proj-1**：人送出的每一則訊息，在聊天畫面裡剛好出現一次、順序不變，整個畫面照 seq 排。在哪裡成立：`crates/agent/src/projection.rs` 的 `project`。
- **INV-proj-2**：後來才到的事件不會改寫已經定下來的部分：切點之前的訊息是之後那份的開頭，已結束的那一輪文字不變（逐步投影＝一次投影）。在哪裡成立：`crates/agent/src/projection.rs` 的 `project`。
- **INV-turn-1**：排隊等這一輪結束的訊息，只有被取消或送出才會離開佇列，不會默默不見；佇列由舊到新。在哪裡成立：`crates/agent/src/projection.rs` 的 `queue_of`、`crates/agent/src/interject.rs` 的 `drain_queue`。
- **INV-turn-2**：同一個討論串同一時間最多一輪在跑，每一輪開始了就會結束。在哪裡成立：`crates/agent/src/runner.rs` 的 `run_thread`、`crates/agent/src/interject.rs` 的 `send_beside`。
- **INV-turn-3**：不管是排隊還是立刻插話，送出的每一則訊息最後都被某一輪讀到（出現在對話裡剛好一次），沒有訊息默默丟掉。在哪裡成立：`crates/agent/src/interject.rs` 的 `send_beside`、`drain_queue`。
- **INV-sched-6**：規則存成文字再讀回來是同一條規則，算出的下一次也一樣（背景工作表裡的那份跟工作流裡的意思相同）。在哪裡成立：`crates/flows/src/schedule.rs` 的 `Rule`（serde）。
- **INV-code-1**：「代碼＋參數」字串解開來一定是做成它的代碼和參數，不管內容有什麼字（引號、大括號、`@i18n:` 本身）；一般文字不會被當成代碼字串。在哪裡成立：`crates/core/src/coded.rs` 的 `coded`、`decode`。
- **INV-tok-1**：記憶的字數估算（token）空字串是 0、加字只會變多、兩段合起來不會比分開算更貴。在哪裡成立：`crates/memory/src/suggest.rs` 的 `tokens`。
- **INV-tok-2**：技能清單的字數估算同樣：空字串是 0、加字只會變多、合起來不比分開算貴。在哪裡成立：`crates/skills/src/index.rs` 的 `tokens_of`。
- **INV-sched-7**：時鐘怎麼跳、計時器被問幾次，到期的時間剛好開始一輪（一次，不管錯過幾次），沒到期的不開始；工作表裡的「下一次」一定在現在之後。在哪裡成立：`crates/flows/src/timer/due.rs` 的 `tick`、`came`。
- **INV-gate-4**：會動手的工具只有在拿到閘為「這個 Bot、這個呼叫、這個工具、這組參數」簽的憑證時才會真的執行；其中任何一樣不同、或沒有憑證，工具一次都不跑，回覆拒絕。在哪裡成立：`crates/tools/src/permit.rs` 的 `guarded`。
- **INV-secret-2**：秘密的值（新增或改過）不會出現在資料庫檔案和新增、修改時寫的任何事件裡（檔案裡只有加密過的），過濾器一定遮得掉它。在哪裡成立：`crates/store/src/secrets/records.rs`、`crates/store/src/secrets/redact.rs`。
