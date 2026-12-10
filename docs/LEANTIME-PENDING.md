# 待搬到 Leantime 的紀錄

Leantime 連不上時，紀錄先寫在這裡（規則在 AGENTS.md 第二節）。一件事一段，欄位跟 AGENTS.md 第八節一樣。連得上之後監督者搬成票和子任務，搬完的段落刪掉。

## 待搬：回答裡的互動內容元件（2026-12-09）
- **改了**：`web/src/ui/markdown/widget/kit/`、`DesignRich.tsx`、`crates/agent/src/prompt.rs`、`docs/UI.md` 八之一
- **決定**：ab- 標籤（卡片、數字卡、圖表等）在沙盒框裡畫；Bot 要給選擇或數字時用可以點的畫面
- **驗證**：`widget.spec.ts`（淺色、深色截圖）
- **commit**：8e0bb420、c2c78bdd

## 待搬：外接 MCP 伺服器（後端＋管理頁，2026-12-09）
- **改了**：新 crate `crates/mcp`（rmcp 3.12.1）、遷移 0070、`server/src/api/mcp.rs`、管理 › 技能「MCP 連線」
- **決定**：工具名 `mcp__伺服器__工具`；唯讀工具（readOnlyHint）不問權限閘；秘密值進保險庫
- **驗證**：`cargo test -p anybot-mcp`、`mcp.spec.ts`
- **commit**：5991e385、ca799df4、254c4346、6bd55461、79fe14ee、ae433878、f7eeadd6
- **還沒做**：HTTP 伺服器的 OAuth 登入

## 待搬：/plan、/goal、/check 和設計 Bot 加強（參考 xai-org/grok-build，2026-12-09）
- **改了**：`crates/agent/src/goal/`、`turn/{plan,goal_end,verify,verify_look,model_use}.rs`、`GoalVerdictLine.tsx`、四個內建技能
- **決定**：/plan 真的只看不改；/goal 先寫驗收條件，說做完時另請一次模型只看不改地逐條對照，最多 5 次；結果寫 `goal.verdict` 事件
- **驗證**：`goal.spec.ts`
- **commit**：f2625b53、fe481fcd、1e36f02d、00f49329、ee1e6b22、b1910af5
- **還沒做**：驗收那次呼叫的用量沒算進這一輪；外接 Agent 在規劃中只是擋下權限要求

## 待搬：打開對話變快（2026-12-09）
- **改了**：`agent/src/projection/steps.rs`（長結果只送前 600 字）、`server/src/api/threads/result.rs`、`server/src/gzip.rs`、`StepResult.tsx`
- **驗證**：最大的對話一頁 2.8MB → 0.81MB（gzip 後 0.28MB），瀏覽器約 0.4 秒畫出來。**缺改之前的畫面時間**（當時沒量，照新的效能規則這次結論只能算「傳輸量變小，畫面時間不確定」）
- **commit**：e0733f1a、62e92ea5

## 待搬：MCP App，MCP 工具的互動畫面在對話裡開（2026-12-10）
- **改了**：`crates/mcp/src/app.rs`、`slot/screen.rs`、`server/src/api/mcp_app*`、`web/src/ui/mcpApp/`、`features/chat/McpAppCards.tsx`
- **決定**：一層 `sandbox="allow-scripts"` 的 srcdoc 框（規格要不同網域的兩層框，自架區網沒有第二個網域，寫在 ARCHITECTURE）；CSP 照伺服器宣告；會改東西的呼叫每次問「這次允許」
- **驗證**：`mcpapp.spec.ts`；真的官方 MCP 服務 budget-allocator 2.0.4 ＋ husky 在真資料複本上試過，畫面出現、滑桿和選單可操作
- **commit**：d57eb1a6、8afc63c6、a158763b、ecd71935，合併 30489da6
- **還沒做**：ui/download-file、tool-input-partial、活動紀錄裡顯示畫面叫的工具；Bot 會另外再畫一份重複的內容（提示詞可補一句）

## 待搬：照 poteto.fyi 的工程方法改開發流程（2026-12-10）
- **改了**：`docs/SUPERVISOR.md`（進度日記搬到 `docs/HISTORY.md`、教訓收成一段）、`AGENTS.md`（過時路徑、效能結論、過夜工作、離線紀錄、真資料複本親手試）、`goal` 內建技能；e2e 自己找瀏覽器、迴圈核心大小檢查、每輪固定提示詞預算只降不升、`scripts/try-real.sh`
- **決定**：同一種錯第二次就做成機器檢查；寫給 agent 的文字能刪就刪

## 待搬：舊版 Bot 一個月資料看到的問題，新版補的五個修正（2026-12-10）
- **來源**：jenny-Host 舊版 AnyBot 12-09 的備份（一個 Bot 替 7 個 Threads 帳號留言，821 輪、6.1 萬次工具呼叫）。帳號 A 用了帳號 B 的人設（11-19 Sunny 寫成懷孕過、11-26 Ghost 帳號發了拾日的文、12-06 寫本蘊放髮之鑰的連結）；存活的 226 條記憶有 39 條一條寫好幾個帳號；人設也被抄進技能和例行任務，更正一份其他份還是舊的。
- **改了**：`agent/src/words.rs`（帶入的記憶：〔筆記〕是誰的就只用在誰身上，新的事記在自己那篇）、`skills/src/words.rs`（自動學技能不抄人設、週數、產品、連結，寫「照記憶〔筆記〕」）、`provider/src/{error,openai,anthropic}.rs`（連不上也重試，只在還沒輸出前）、`server/src/flow_hands.rs`＋`err.flow_bot_stopped`（工作流 Bot 停下照實說，不再說「你停止了」）、`store/src/backup.rs`（清掉 6 小時以上的 `.part`）、`browser/src/act/nav.rs`（open 指名別的設定檔開在那個設定檔的分頁）
- **決定**：建議使用者一個帳號一個 Bot（記憶本來就分 Bot；螢幕被占用時第二個 Bot 有自己的桌面），共用規則記成「全部 Bot」的筆記。沒加「釘選＝不能改」：使用者更正帳號卡時本來就要改它。沒設主回合的 max_tokens：OpenAI 新推理模型不收這個參數，舊版失控只一次。工作流和 remember 的工具說明沒加字：每輪固定提示詞預算只降不升，改放在帶入記憶那段（有記憶才出現）。
- **驗證**：`cargo test -p anybot-provider -p anybot-store -p anybot-skills -p anybot-agent` 全過；`open_with_another_profile_named_uses_a_tab_of_that_profile`（真 Chromium）拿掉修正會失敗、有修正會過；`the_fixed_prompt_of_a_new_bot_stays_under_its_budget` 過
- **commit**：c254a9c0（訊息只寫了記憶那條，其實五個修正都在裡面：前一次 commit 失敗時檔案留在暫存區，被一起 commit 了；規則不准 amend，所以寫在這裡）
- **還沒做**：`computer` 走真桌面多帳號發文的情境評測；無人值守的排程遇到核准卡仍要等 30 分鐘
