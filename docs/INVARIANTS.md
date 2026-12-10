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
- **INV-i18n-1**：網頁的繁中和英文字典 key 一樣、`{名}` 空格一樣。在哪裡成立：`web/src/i18n/coverage.test.ts`。
- **INV-i18n-2**：伺服器的字典同一個語言裡 key 不重複（不會被先找到的蓋掉），繁中和英文的 key、`{名}` 空格一樣。在哪裡成立：`crates/core/src/catalog.rs`。
