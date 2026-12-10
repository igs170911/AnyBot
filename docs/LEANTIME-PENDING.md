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
