# 待搬到 Leantime 的紀錄

Leantime 連不上時，紀錄先寫在這裡（規則在 AGENTS.md 第二節）。一件事一段，欄位跟 AGENTS.md 第八節一樣。連得上之後監督者搬成票和子任務，搬完的段落刪掉。

## 待搬：可靠性計畫 Slice A（第一步）— 改了沒確認的檢查逐一對象

**狀態**：Slice A 只完成 A2 的第一步（規則層）。A1 證據帳本（事件、EffectRecord、EvidenceRef）和 A3 在 exec 層的整合測試還沒做。

<p><b>改了</b>：`crates/core/src/rules/verify.rs`、`verify/bug_props_tests.rs`、`crates/agent/src/turn/reply.rs`（`note_run` 多記 `path` 與 `command`）、`docs/INVARIANTS.md`（新增 INV-rule-1）。</p>
<p><b>決定</b>：未確認的變更改成「對象（檔案路徑／瀏覽器頁面／螢幕）＋清單」。讀回同一個檔案、再看同一頁或畫面才清掉；讀別的檔案、列資料夾、抓網頁不算。shell／terminal 只清掉**指令文字裡點名該檔案**的變更；沒點名的成功指令（如 `echo ok`、`cargo test`）不再算確認。這是產品語意的改變（原本任何成功指令都算確認），依計畫 A2 的要求做，但 `cargo test` 這類實際驗證也會被標成未確認，需要使用者確認是否接受（或交給 Slice B 的驗收指令來承擔）。bug 屬性測試 cad8e2a6 改成獨立的參考模型，並依規定在 INVARIANTS.md 寫明改動原因。</p>
<p><b>舊版對照</b>：本計畫只對照現有程式（`verify.rs` 舊版的單一 open bool），沒有參考舊版 AnyBot。</p>
<p><b>驗證</b>：修正前（暫時換回舊的 `unverified` 本體）`cargo test -p anybot-core rules::verify` 有 5 個測試失敗（a_check_of_another_file…、a_command_checks_only…、every_change_needs_its_own_check、a_listing_or_a_web_page…、屬性測試）。修正後 `cargo test -p anybot-core rules::` 27 通過；`cargo test -p anybot-agent turn::reply` 13 通過；`make check-fast` 通過（check-invariants 53 條都有測試點名）。</p>
<p><b>commit</b>：d30773a5（修正：改了沒確認的檢查只看同一個檔案、頁面或畫面（INV-rule-1））</p>
<p><b>給你驗收</b>：Slice A 整體尚未完成，這一步不需要單獨驗收；等 A1 與 A3 完成後一起驗收。</p>

## 待搬：可靠性計畫 Slice A（第二步）— 事件重播與端到端測試

**狀態**：Slice A 仍未完成。已完成：A2（逐一對象）、A3 的回合層測試、A1 的一部分（判斷改由事件表決定）。未完成：A1 的完整帳本（EffectRecord、CheckRecord、EvidenceRef、工具結構化證據：退出碼、hash、HTTP status、artifact 引用）和 exec 層的假 JSON／提示注入、截斷、取消等反例。

<p><b>改了</b>：`crates/store/src/threads.rs`（新增 `turn_tool_events`）、`crates/agent/src/turn/reply/runs.rs`（新檔，`runs_of` 由 `tool.call`、`tool.finished` 重建）、`crates/agent/src/turn/reply.rs`（移除記憶體的 runs，改成計數 `count_run`）、`reply/check.rs`、`exec.rs`、`reply/check_unverified_tests.rs`（新檔，5 個端到端測試）、`docs/INVARIANTS.md`（新增 INV-rule-2）。</p>
<p><b>決定</b>：回答前的判斷從事件表讀這一輪的工具紀錄，不再依賴記憶體，所以重啟後接著跑的輪次不會漏判（INV-rule-2）。計數 `ran()` 保留在記憶體（只給目標迴圈的停滯判斷用，重啟後歸零可接受，已記錄）。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent turn::reply` 20 通過（含 2 個重播測試、5 個端到端測試）；`cargo test -p anybot-agent` 全部 405 通過；`cargo test -p anybot-store --lib` 383 通過，1 個失敗 `search_index::tests::a_changed_body_is_found_and_0079_repairs_what_was_lost`，這個失敗在 origin/main 上就存在（修正只在未合併的 PR #12 分支），與本次改動無關；`make check-fast` 通過（check-invariants 54 條）。</p>
<p><b>commit</b>：5c01ea25（修正：改了沒確認的判斷改讀這一輪的事件紀錄，重啟後不會漏判（INV-rule-2））</p>
<p><b>給你驗收</b>：尚未，Slice A 還沒完成。</p>

## 待搬：可靠性計畫 Slice A（第三步）— 回合層的反例測試

**狀態**：Slice A 仍未完成（A1 完整帳本、A3 的截斷／取消／逾時反例未做）。

<p><b>改了</b>：`crates/agent/src/turn/reply/check_unverified_tests.rs`（新增 3 個端到端測試：被拒絕的改動、工具輸出宣稱「已驗證」、失敗的讀取文字寫「內容正確」）。</p>
<p><b>決定</b>：這一步只加測試，行為不變，證明 INV-rule-1 在拒絕閘和假宣稱輸出下仍成立。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent check_unverified` 8 通過；`make check-fast` 通過。</p>
<p><b>commit</b>：見 PR #15（分支 cursor/reliability-ledger-a3-30d5）。</p>
<p><b>給你驗收</b>：尚未，Slice A 還沒完成。</p>

## 待搬：可靠性計畫 Slice A1（第一步）— 未確認的改動記下事件序號

**狀態**：A1 仍未完成。這一步只讓「未確認的改動」帶著記錄它的事件序號（`seq`），供之後的證據帳本引用。完整帳本（EffectRecord、CheckRecord、EvidenceRef、工具結構化證據）還沒做。

<p><b>改了</b>：`crates/core/src/rules/verify.rs`（`Run` 新增 `seq`；新增 `OpenChange { target, seq }` 與 `open_changes`；`unverified` 改由它判斷）、`verify/bug_props_tests.rs`（參考模型的產生器補上 `seq`）、`crates/agent/src/turn/reply/runs.rs`（`runs_of` 把 `tool.finished` 的 `seq` 放進 `Run`）。</p>
<p><b>決定</b>：`seq` 用 `Option<u64>`，沒有對應事件時是 `None`，不硬造序號。`target` 是人能看的名稱（檔案路徑、`browser page`、`screen`），沒有路徑時是 `(no path)`。判斷邏輯不變，只是把開著的變更和它的序號一起回傳。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-core rules::` 28 通過（含新增的 `an_open_change_names_the_event_that_recorded_it`）；`cargo test -p anybot-agent turn::reply` 24 通過（含新增的 `a_run_names_the_event_that_ended_it`）；`make check-fast` 通過（check-invariants 54 條）。</p>
<p><b>commit</b>：d3ee8a63（功能：未確認的改動記下是哪一筆事件留下的（INV-rule-1、INV-rule-2））</p>
<p><b>給你驗收</b>：尚未，Slice A 還沒完成。</p>

## 待搬：可靠性計畫 Slice A（A1 完整帳本＋A3 反例收尾）— Master Plan M1 R-A

**狀態**：Slice A（R-A：具資源關聯的型別化證據帳本＋A3 反例測試）已完成，可交驗收。接下來進入 Master Plan M1 的 R-B（Task Contract 與 Completion Gate）。

<p><b>改了</b>：`crates/core/src/rules/ledger.rs`（新檔：`EffectKind`、`ObservationStatus`、`CheckStatus`、`EvidenceRef`、`EffectRecord`、`CheckRecord`、`Ledger::from_runs`，追蹤 `(machine, target)` 的 revision 與 open effects）、`crates/core/src/rules/verify.rs`（`Run` 新增 `call_id`、`machine`、`truncated`；`Subject` 納入 `machine`；截斷檢查不可解除 open）、`crates/core/src/rules.rs`、`crates/core/src/lib.rs`、`crates/agent/src/turn/reply/runs.rs`（依 `seq` 排序與去重、填入 `call_id`/`machine`/`truncated`、補亂序重複重播與 cancel/timeout/truncated 測試）、`crates/agent/src/turn/reply/check_unverified_tests.rs`（補未知工具、第二次改動重開、截斷讀取反例）。</p>
<p><b>決定</b>：以事件表為唯一真相，`Ledger::from_runs` 為純投影，不另開資料庫表。跨 machine 同名檔案互不清除；同一資源再次修改遞增 revision 並重開；`detail.truncated == true` 或非 `done`（`failed`/`denied`/`stopped`/unknown）一律不得清除未驗證變更；亂序或重複 `seq` 事件重播結果一致。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-core rules::` 32 通過；`cargo test -p anybot-agent turn::reply` 29 通過；`make check-fast` 通過（check-invariants 54 條）。</p>
<p><b>commit</b>：9867f170（PR #16，分支 cursor/reliability-ledger-a1-30d5）</p>
<p><b>給你驗收</b>：Slice A（R-A）已完成，請審閱並合併 PR #16；合併後接續 Master Plan M1 的 R-B（Execution Contract + Completion Gate）。</p>

## 待搬：Master Plan M1 (R-B 第一步) — 雙狀態模型與確定性 Completion Gate

**狀態**：R-B 第一步（雙狀態分離：`Turn lifecycle` vs `TaskAssessment`，以及統一在 `turn.ended` 寫入確定性評估）已完成；接下來 R-B 第二步將接續 Flow 整合（`flow_hands::answer` 消費 `TaskAssessment`）與 `/goal` 契約化。

<p><b>改了</b>：`crates/core/src/rules/assessment.rs`（新檔：`TaskAssessment` 列舉與確定性 `assess_turn`）、`crates/core/src/rules.rs`、`crates/core/src/lib.rs`、`crates/core/src/events/kinds.rs`（`turn.ended` 註冊選填欄位 `assessment`、`open_effects`）、`web/src/lib/generated/events.ts`（`make gen-types` 產生）、`crates/agent/src/turn/record.rs`（`finish`／`finish_failed` 統一從事件表與 work notes 計算並寫入 `assessment`、`open_effects`）、`crates/agent/src/turn/reply/check_unverified_tests.rs`（新增純問答／未驗證／已驗證的 `turn.ended` 端到端測試）、`docs/INVARIANTS.md`（新增 INV-rule-3）。</p>
<p><b>決定</b>：在所有結束入口（`finish`、`finish_failed`）統一由事件表重建 `Ledger` 並呼叫 `assess_turn`，避免任何 `End::Done` 旁路。純問答（無副作用、無 goal）不增加模型呼叫，評估為 `not_applicable`；有未解除 `open` 副作用或未驗證 goal 時，即使 `reason == "done"` 或文字宣稱完成，也必為 `unverified`。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-core rules::` 38 通過；`cargo test -p anybot-agent turn::reply` 30 通過；`make gen-types` 同步前端型別；`make check-fast` 通過（check-invariants 55 條）。</p>
<p><b>commit</b>：a1ab7d66（分支 cursor/m1-completion-gate-30d5）</p>
<p><b>給你驗收</b>：R-B 第一步已完成，請審閱並合併；合併後接續 R-B 第二步（Flow 消費 `TaskAssessment` 與 `/goal` 契約化）。</p>

## 待搬：Master Plan M1 (R-B 第二步) — 工作流消費 TaskAssessment

**狀態**：R-B（雙狀態模型＋確定性 Completion Gate＋Flow 整合）已完成。接下來進入 Master Plan M1 的 S-3/S-4/S-5（Strict args、依賴執行、ACP 權限語意）或 T-2/T-3（Normalized usage 與 shared budget）。

<p><b>改了</b>：`crates/agent/src/projection.rs`、`crates/agent/src/projection/bot.rs`（`Item::Bot` 投影 `turn.ended` 的 `assessment`）、`crates/agent/src/answer.rs`（`TurnEnd` 新增 `Unverified(String)`；`Unverified`/`Partial`/`Blocked` 回傳 `Unverified`，純文字 `NotApplicable`／已驗證 `Verified`／舊資料 `None` 維持 `Done`）、`crates/server/src/flow_hands.rs`（`TurnEnd::Unverified` 回傳 `flow_bot_unverified` 錯誤，不啟動下游節點）、`crates/core/src/catalog/{zh_tw_more,en_more}.rs`、`web/src/i18n/{zh,en}/err.ts`（補齊 `flow_bot_unverified` 文案）、`web/src/lib/generated/api.ts`（`make gen-types`）、`crates/agent/src/turn/reply/check_unverified_tests.rs`（新增 `turn_end_returns_unverified_when_changes_were_not_checked`）。</p>
<p><b>決定</b>：純文字工作流（`not_applicable`）與舊事件（`None`）維持 `TurnEnd::Done` 向下相容；做了副作用卻未通過確定性驗收的回合回傳 `TurnEnd::Unverified`，讓工作流在 `flow_hands::answer` 阻斷，不繼續執行下游節點。</p>
<p><b>舊版對照</b>：未參考舊版。</p>
<p><b>驗證</b>：`cargo test -p anybot-core catalog` 4 通過；`cargo test -p anybot-agent turn::reply` 31 通過；`make gen-types` 同步前端型別；`make check-fast` 通過（check-invariants 55 條）。</p>
<p><b>commit</b>：20fbb4d5（分支 cursor/m1-flow-assessment-30d5）</p>
<p><b>給你驗收</b>：R-B 第二步已完成，請審閱並合併；合併後接續 Master Plan M1 的 S-3/S-4/S-5。</p>

## 待搬：Master Plan M1 (S-3、S-4) — 工具參數 schema 檢查與依資源的執行順序

**狀態**：M1 的 S-3（明確的工具參數）與 S-4（依資源相依性執行）已完成，可交驗收。S-5（ACP 權限與實際效果語意）尚未開始。

<p><b>改了</b>：`crates/agent/src/turn/args.rs`（`parse` 改成 `Parsed::{Args, Several, Broken}`；新增 `check`（required、type、enum、整數、非物件）與 `read`（解析＋檢查，回傳參數和拒絕文字））、`crates/agent/src/turn/exec.rs`（`admit` 改用 `args::read`，拒絕時照舊先送 `tool.call` 再回 `failed`；移除 `Ready.note`；`Ready` 新增 `resource`）、`crates/agent/src/turn/verify_look.rs`（同樣用 `args::read`）、`crates/agent/src/words.rs`（`several_json` 換成 `several_args`，新增 `invalid_arguments`，兩者都是 `error`＋`field`／`count`＋`repair_hint` 的 JSON）、`crates/agent/src/turn/footprint.rs`（新檔：`Resource`、`Hold`、`Footprint`、`of`、`resource_of`、`lexical`）、`crates/agent/src/turn/batch.rs`（`PathLocks` 換成 `Locks`：步驟層 `RwLock`＋每個資源一個 `Mutex`）、`crates/agent/src/turn/parallel_tests.rs` 改名為 `batch_tests.rs`、`crates/agent/src/turn/exec_tests.rs`、`crates/agent/src/test_support/scripted.rs`（`Probe` 新增 `schema`、`kind`，新增 `typed`、`running`）、`docs/INVARIANTS.md`（新增 INV-tool-1、INV-tool-2）。</p>
<p><b>決定</b>：(1) 參數先過 schema 才進 `place`／閘之後的執行；多段 JSON 一律不執行，回 `several_json_objects` 和段數，不猜哪一段。(2) 未知欄位不拒絕（舊模型呼叫照常跑），null 的可選欄位視為沒給。(3) 工具的範圍用 `Tool::kind`：`run` 或沒有路徑的 `write`／`send` 視為範圍不明，獨占步驟鎖；有 `path` 的呼叫用 `paths::real_path`（與閘、檔案工具同一條解析）得到真實路徑，加上機器（`hand_of`）當 key；遠端機器的路徑只能做詞法正規化（只有那台機器能解析）。(4) `one_at_a_time` 的工具照舊依工具名排序。(5) `kind` 為 `None` 的工具視為不碰世界（`wait`、`now` 等可並行），依 `Tool::kind` 文件的定義。(6) 權限（permit）在工具的 `run` 內驗（`tools/permit.rs`），發生在等鎖之後，所以等鎖期間過期的憑證仍會被擋。</p>
<p><b>舊版對照</b>：未參考舊版（規格在主計畫 S-3、S-4）。</p>
<p><b>驗證</b>：修之前先跑新測試（紅燈）：`cargo test -p anybot-agent -- parallel_tests` 三個順序測試失敗（`a_shell_after_a_write…`、`a_write_after_a_shell…`、`the_same_file_spelled_two_ways…`）；`exec_tests::several_json…` 與 `a_call_that_breaks_its_schema…` 失敗（`{"lines":2}` 還是跑了）。修之後：`cargo test -p anybot-agent` 426 通過、7 忽略（真服務的測試）；`make check-fast` 通過（check-invariants 57 條）。</p>
<p><b>commit</b>：8ccc8ade（分支 cursor/m1-strict-args-deps-30d5）</p>
<p><b>給你驗收</b>：M1 的 S-3、S-4 已完成，請審閱並合併此 PR；合併後接續 S-5（ACP 權限與實際效果語意）。</p>

## 待搬：Master Plan M1 (S-5) — ACP 權限與實際效果語意

**狀態**：S-5 已完成，可交驗收。S-5b（工具結果的可信中繼資料）與 S-6 尚未開始。

<p><b>改了</b>：`crates/provider/src/acp/host.rs`（新增 `HostCall::Settled` 與 `HostLink::settled`）、`crates/provider/src/acp/permission.rs`（`settled` 從 `tool_call_update` 讀出完成或失敗）、`crates/provider/src/acp/turn.rs`（`host_update` 拆出；允許的動作由代理回報後才送 settle）、`crates/provider/tests/{acp_host,acp_every_action,real_acp}.rs`（比對補上 `Settled`）、`crates/agent/src/turn/host.rs`（`allowed_to_run`、`report_outcome`、`report_queued`、`close_unseen`；允許的動作要等代理回報，沒回報就是 `unknown`）、`crates/agent/src/turn/call.rs`（`attempt_once` 結束後先排空佇列的 settle，再關掉未回報的動作；`serve_host_call` 處理 settle 時不先排空代理的文字，避免事件流裡的 Done 把回合提前結束）、`crates/agent/src/turn.rs`／`turn/start.rs`（`awaiting` 記錄等待回報的呼叫；`base_of` 拆出來讓 `run` 不超過 80 行）、`crates/agent/src/turn/host_tests.rs`（INV-tool-3 的 5 個測試，並把兩個「代理自己做、沒回報」的期望改成 `unknown`）、`crates/core/src/rules/verify.rs`（`Run.unseen`）、`crates/core/src/rules/ledger.rs`（未回報的修改算作未解除）、`crates/agent/src/turn/reply/runs.rs`、`crates/core/src/events/kinds.rs`（`tool.finished` 的 outcome 新增 `unknown`）、`web/src/lib/generated/events.ts`（`make gen-types`）、`web/src/lib/chatTypes.ts`、`web/src/features/chat/stepState.ts`（`unknown` 顯示為「結果不明」，狀態色為未測試）、`web/src/i18n/{zh,en}/chat.ts`、`docs/INVARIANTS.md`（INV-tool-3）。</p>
<p><b>決定</b>：ACP 的允許只代表「可以做」，不代表做成；只有代理回報 `completed` 才是 `done`，回報 `failed` 是 `failed`，允許了卻沒回報（回合結束、被停止、斷線）是 `unknown`。`unknown` 的修改算作未解除，讓回合不會被評為已驗證。`unknown` 在網頁上不顯示成失敗也不顯示成成功，而是「結果不明」。</p>
<p><b>舊版對照</b>：未參考舊版（規格在主計畫 S-5 與 INV-tool-3）。</p>
<p><b>驗證</b>：修之前（改寫 settle 排序前）`a_reported_failure_is_failed_not_done` 得到 `unknown` 而不是 `failed`（紅燈）；修之後 `cargo test -p anybot-agent` 432 通過、7 忽略；`cargo test -p anybot-core` 92 通過；`cargo test -p anybot-provider` 全部通過（acp_host 20、acp_every_action 等）；`npm exec --no -- vitest run src/features/chat src/i18n src/lib/chatEvents` 59 檔 312 測試通過；`make check-fast` 通過（check-invariants 58 條）。</p>
<p><b>commit</b>：bcfe5dd4（分支 cursor/m1-acp-status-semantics-30d5）</p>
<p><b>給你驗收</b>：S-5 已完成，請審閱並合併；合併後接續 S-5b（工具結果的可信中繼資料）與 S-6。</p>

## 待搬：Master Plan M1 (S-5b，第一步) — 指令只有讀取該檔案時才算檢查

**狀態**：S-5b 進行中。第一步（echo 寫出檔名不再算成「檢查」）已完成；可信工具結果中繼資料（前後雜湊、partial／empty 標記、瀏覽器點擊無效果的判斷）尚未開始，列為 S-5b 第二步。

<p><b>改了</b>：`crates/core/src/rules/verify.rs`（`READS` 清單與 `shows`；`names` 改為只有讀取類程式（cat、head、tail、sed、awk、grep、rg、diff、cmp、wc、sha256sum、md5sum、stat、less、more、nl）且該段含檔名才算檢查；以 `|`、`;`、`&`、換行切段，跳過前置的 `VAR=…`）、`crates/core/src/rules/verify/bug_props_tests.rs`（oracle 改成同一規則；新增屬性 `writing_a_files_name_is_never_reading_it`；產生器加入 `echo a.txt`、`printf a.txt`）。</p>
<p><b>決定</b>：這一步只收窄「指令算檢查」的條件，不改 `ok`（exit 0 仍是 done）。讀取類清單是保守的：只列會把檔案內容顯示出來的程式，`echo`／`printf` 不在內。`grep PAT a.txt` 這類以檔名當 pattern 的罕見寫法仍會被算為檢查，這是已知限制。瀏覽器點擊無效果的判斷需要前後雜湊，留到第二步，不在這一步假裝完成。</p>
<p><b>舊版對照</b>：未參考舊版（規格在主計畫 S-5b）。</p>
<p><b>驗證</b>：修之前 `cargo test -p anybot-core an_echo_that_names_the_file_does_not_check_it` 失敗（`echo a.txt` 被算為檢查，紅燈）；修之後 `cargo test -p anybot-core` 94 通過；`cargo test -p anybot-agent` 432 通過、7 忽略；`make check-fast` 通過（check-invariants 58 條）。</p>
<p><b>commit</b>：d10ea8e1（分支 cursor/m1-trusted-result-meta-30d5）</p>
<p><b>給你驗收</b>：S-5b 第一步已完成，可審閱；第二步（工具結果的前後雜湊、partial／empty、瀏覽器點擊無效果）接著做，整個 S-5b 完成前不設票為 2。</p>

## 待搬：Master Plan M1 (S-5b，第二步) — 截斷旗標與瀏覽器點擊無效果

**狀態**：S-5b 第二步部分完成。截斷旗標與點擊無效果已完成；檔案編輯的前後雜湊與空結果旗標尚未做，S-5b 仍未完成，票維持 4。

<p><b>改了</b>：`crates/tools/src/tool.rs`（新增 `clipped`，`clip` 改用它）、`crates/tools/src/lib.rs`、`crates/agent/src/turn/exec.rs`（`finished_with` 在截斷時寫入頂層 `truncated`）、`crates/core/src/events/kinds.rs`（`tool.finished` 登記 `truncated`，`make gen-types` 同步）、`crates/agent/src/turn/reply/runs.rs`（`truncated` 讀頂層或 detail；`no_effect` 讀 `detail.effect == "none"`）、`crates/core/src/rules/verify.rs`（`Run.no_effect`；`open_changes` 用 `Open{subject, seq, stuck}`：沒改變頁面的點擊開出的修改，看同一頁不會解除，之後真的改變頁面的動作取消 `stuck`，但仍要被檢查）、`crates/core/src/rules/{assessment,ledger}.rs` 與 `verify/bug_props_tests.rs`（Run 字面值補 `no_effect: false`）、`crates/browser/src/act.rs`（`Snapshot::moved_since`：網址、標題或文字行集合不同即算移動）、`crates/browser/src/act/step.rs`（`click` 回傳 `(文字, 是否移動)`，對話框開啟算移動；沒移動時 `ToolOutput` 帶 `effect: "none"`）、`docs/INVARIANTS.md`（INV-tool-4、INV-tool-5）。</p>
<p><b>決定</b>：(1) 截斷旗標由執行器寫，因為只有它知道結果被切了；先前 `truncated` 只在測試裡出現，正式環境沒有任何來源，等於從未生效。(2) 無效果的點擊不被當成失敗（execution 層仍是 `done`），但它開出的修改不因再看同一頁而解除：這是 INV-tool-5 的內容。(3) 檔案編輯沒有套用同樣的規則：寫入相同內容常是合法的 no-op（檔案已經是想要的樣子），如果把它標為不能解除，會造成假的「未驗證」。所以檔案的前後雜湊只在下一步記錄，並與讀回檢查一起設計，不在這一步。(4) 空結果旗標尚未做。</p>
<p><b>舊版對照</b>：未參考舊版（規格在主計畫 S-5b）。</p>
<p><b>驗證</b>：修之前：`cargo test -p anybot-core a_click_that_changed_nothing…` 行為上失敗（之後的讀取清除了無效果的點擊，紅燈）；`anybot-browser` 的 `moved_since` 與 `anybot-tools` 的 `clipped` 在實作前無法編譯（紅）；`a_very_long_result…` 在加入 `truncated` 到事件表前失敗（事件因未登記欄位被丟棄，紅燈）。修之後：`cargo test -p anybot-core` 95 通過；`-p anybot-agent` 434 通過、7 忽略；`-p anybot-tools` 82 通過；`-p anybot-browser` 93 單元通過、58 整合通過；`make check-fast` 通過（check-invariants 60 條）。</p>
<p><b>commit</b>：209d1981（分支 cursor/m1-result-evidence-delta-30d5）</p>
<p><b>給你驗收</b>：S-5b 第二步的截斷旗標與點擊無效果已完成，請審閱；檔案前後雜湊和空結果旗標待下一步。</p>

## 待搬：Master Plan M1 (S-5b，第三步) — 檔案內容雜湊與讀取完整性

**狀態**：S-5b 的驗收項目已可審閱：ACP 允許後未回報（S-5）、echo 不算檢查、點擊無效果、截斷與部分讀取、讀到舊內容不清除編輯都有測試。未做的是主計畫列為「可選擴充」的中繼資料（資源參照、新鮮度、失敗類型），以及除檔案與瀏覽器點擊外的工具空結果旗標。票可在使用者驗收後設 0。

<p><b>改了</b>：`crates/files/Cargo.toml`（新增 `sha2 = "=0.10.9"`，與 gate、machine、browser 同一版本）、`crates/files/src/read.rs`（`window` 取代 `numbered_within`，回傳是否顯示了整個檔案；`read` 的 detail 帶 `sha256`（完整位元組的雜湊）與 `truncated`（只讀到一部分，或輸出被省略））、`crates/files/src/edit.rs`（detail 帶寫入後內容的 `sha256`）、`crates/core/src/rules/verify.rs`（`Run.hash`；`Open` 記住編輯後的雜湊；讀取只在內容雜湊相同、且沒有停在 stuck 時才清除；任一方沒有雜湊就照舊）、`crates/core/src/rules/verify/tests.rs`（原本內嵌的測試搬出，讓 `verify.rs` 回到 500 行以下）、`crates/agent/src/turn/reply/runs.rs`（讀 `sha256`）、`crates/core/src/rules/verify/bug_props_tests.rs`（屬性：讀到的雜湊等於寫入的才清除）、`docs/INVARIANTS.md`（INV-tool-6）、`Cargo.lock`。</p>
<p><b>決定</b>：(1) 雜湊放在工具 detail，不放進模型看到的文字，也不用 `DefaultHasher`（它的結果不穩定，會寫進事件表）。(2) 讀取的完整性用同一個 `truncated` 旗標：它在 S-5b 第二步已是「不能用來驗收」的意思，這裡只是讓 `read_file` 也會寫。(3) 空結果：空檔案的讀取雜湊與寫入後的內容不同，所以不會清除編輯；其他工具的空結果（例如空頁面）沒有另外標記。(4) 檔案的 no-op 寫入（內容不變）仍不套用 stuck 規則，理由同第二步。</p>
<p><b>舊版對照</b>：未參考舊版（規格在主計畫 S-5b）。</p>
<p><b>驗證</b>：修之前：`a_read_of_other_content_does_not_check_an_edit` 行為上失敗（舊內容的讀取清除了編輯，紅燈）；`window` 的測試在實作前無法編譯（紅）。修之後：`cargo test -p anybot-core` 97 通過（含屬性 `a_read_clears_an_edit_only_when_it_saw_what_the_edit_wrote`）；`cargo test -p anybot-agent` 434 通過、7 忽略；`cargo test -p anybot-files` 218 通過、2 忽略；`make check-fast` 通過（check-invariants 61 條）。</p>
<p><b>commit</b>：6cb9bb01（分支 cursor/m1-file-content-hash-30d5）</p>
<p><b>給你驗收</b>：S-5b 可審閱。若同意，票設 2 → 使用者驗收後設 0；可選中繼資料另開票。</p>

## 待搬：Master Plan M1 (S-6) — 適應性步驟契約（第一步：不准用改筆記降低驗收）

**狀態**：S-6 只完成了「防止用改 checklist 規避 Completion Gate」這一半。StepIntent 的完整資料（`step_id`、`criterion_ids`、`kind`、`target_refs`、`depends_on`、`evidence_refs`、`budget_ref`）還沒有寫進事件，也還沒有依唯讀／操作推導 kind。票不設 2，下一步再做。

<p><b>改了</b>：`crates/agent/src/goal/notes.rs`（`lowered`：目標還沒驗收通過時，比較新舊筆記，回報被刪或被改寫的目標與「驗收：」條件；新增、勾選、排序不算）、`crates/agent/src/goal/notes_props_tests.rs`（屬性：新增與勾選永遠不降低；刪一條驗收一定被回報）、`crates/agent/src/goal.rs`（宣告屬性測試）、`crates/agent/src/turn/plan.rs`（`notes_refusal`：只擋 `work_notes`）、`crates/agent/src/turn/exec.rs`（在 `plan_refusal` 之後、重複呼叫檢查之前呼叫，結果是 `denied`，不寫進 `work.notes`）、`crates/agent/src/goal_words.rs`（`notes_lowered` 的回覆文字）、`crates/agent/src/turn/plan_tests.rs`（新測試；舊的「照這個計畫做」測試原本的筆記會刪掉驗收行，改成保留它）、`docs/INVARIANTS.md`（INV-step-1）。</p>
<p><b>決定</b>：(1) 只在目標未驗收（`verified` 為假）時擋；通過後的筆記可以改寫。(2) 改寫驗收的文字也算降低（即使更嚴格），要補充就新增一行。(3) 只擋 `work_notes` 工具；引擎自己寫的筆記（`goal_end.rs`、`plan.rs`、`/goal` 的種子）不經過這裡，所以不受影響。(4) 刪掉目標那一行也擋，否則可以用刪目標繞過 Gate。(5) 沒有新事件欄位，避免還沒有消費者的資料。</p>
<p><b>舊版對照</b>：無（主計畫 S-6）。</p>
<p><b>驗證</b>：修之前：`an_open_goal_cannot_have_its_criteria_dropped_from_the_notes` 失敗（第二次筆記被寫入，紅燈）；單元測試 `an_open_goal_keeps_its_goal_and_criteria_but_may_gain_lines` 失敗於「已通過的目標」的斷言（測試寫錯，已修為 `VERIFIED_MARK`）。修之後：`cargo test -p anybot-agent` 438 通過、7 忽略；`cargo test -p anybot-tools` 82 通過；屬性測試兩條通過；`make check-fast` 通過（invariants 62 條）。</p>
<p><b>未做</b>：StepIntent 的完整欄位與 kind 推導；「大量建立子步驟」的規避（目前只擋改驗收，不限制新增步驟數）；`host.rs` 的遠端請求路徑沒有掛這道檢查（那條路徑目前只用於 ask，不會執行 `work_notes`）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-s6-step-contract-30d5）</p>

## 待搬：Master Plan M1 (S-6，第二步) — 每個工具呼叫的 StepIntent（最小版）

**狀態**：StepIntent 的最小版完成：每個工具呼叫的 `tool.call` 都帶 `step`，`kind` 由工具名和參數推導（只看是 `observe`，其他是 `act`），`id` 是呼叫編號。S-6 還沒完成：完整欄位（`criterion_ids`、`target_refs`、`depends_on`、`evidence_refs`、`budget_ref`）、模型提供的語意欄位、以及 `verify`／`deliver` 種類都還沒做，等 S-7／S-9 需要時再接。票不設 2。

<p><b>改了</b>：`crates/core/src/looks.rs`（`step_kind`，與 `only_looks` 同一套判斷）、`crates/core/src/lib.rs`（匯出）、`crates/core/src/events/kinds.rs`（`tool.call` 註冊選填欄位 `step`）、`crates/agent/src/turn/exec.rs`（`admit` 在 `tool.call` 寫入 `step`）、`crates/agent/src/turn/exec_tests.rs`（回合測試）、`web/src/lib/generated/events.ts`（`make gen-types` 產生）、`docs/INVARIANTS.md`（INV-step-2）。</p>
<p><b>決定</b>：(1) `kind` 只用 `observe`／`act` 兩種，因為只能從工具名和參數推導；`verify`、`deliver` 需要模型或更多上下文，留到後面。(2) `work_notes` 這類記錄用的呼叫算 `act`，因為它會改變狀態；欄位只描述呼叫做什麼，不評斷價值。(3) `step_id` 直接用呼叫編號，不另外編號，避免一個新的計數器需要跨重試保持一致。(4) 不呼叫模型、不多讀一次資料庫。(5) 沒有用 `tool.call` 既有的 `kind` 欄位，那個欄位是工具的 UI 種類。</p>
<p><b>舊版對照</b>：無（主計畫 S-6）。</p>
<p><b>驗證</b>：修之前：`every_call_says_whether_it_only_looks_or_acts` 失敗（`step` 為空，紅燈）。修之後：該測試通過；`a_call_is_an_observation_when_it_only_looks_and_an_act_otherwise` 通過；`cargo test -p anybot-agent` 439 通過、7 忽略；`cargo test -p anybot-core` 98 通過；`make check-fast` 通過（invariants 63 條）。</p>
<p><b>未做</b>：`host.rs` 與 `exec.rs` 另外兩處 `tool.call` 的發出點（遠端與 ask 路徑）還沒寫 `step`；`criterion_ids` 等欄位。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-s6-step-intent-30d5）</p>

## 待搬：Master Plan M1 (S-6，第三步) — StepIntent 完整欄位與 verify／deliver

**狀態**：S-6 的 StepIntent 完成：每個 `tool.call`（包括被拒絕、被取消、ask 路徑的呼叫）都帶 `step`，欄位是 `id`、`kind`（observe／act／verify／deliver）、`target`、`depends_on`、`criterion_ids`、`evidence_refs`，全部由工具名、參數和之前真的跑過的步驟推導，模型不用寫，也不多一次模型呼叫。`budget_ref` 與 `target_refs`（資源參照）留到 S-7／S-9：目前只有路徑或網址，沒有統一的資源參照格式。票不設 2。

<p><b>改了</b>：`crates/core/src/steps.rs`（新增：`Kind`、`Ran`、`Intent`、`intent`）、`crates/core/src/steps/props_tests.rs`（屬性：verify 和 deliver 只指向同一目標最近的一次 act）、`crates/core/src/looks.rs`（移除 `step_kind`，由 `steps::intent` 取代）、`crates/core/src/lib.rs`（`pub mod steps`）、`crates/agent/src/turn/step_log.rs`（新增：`StepLog`，`plan_step` 在呼叫前推導，`end_step` 在結束時記錄真的跑過的呼叫）、`crates/agent/src/turn.rs`（欄位 `steps`，模組宣告）、`crates/agent/src/turn/start.rs`（初始化）、`crates/agent/src/turn/exec.rs`（`admit` 寫 step；`finished_with` 多一個 `ran` 參數，只有執行過的呼叫才記錄；`finished_ran`；`cancelled` 也帶 step）、`crates/agent/src/turn/host.rs`（ask 路徑的 `show_call` 帶 step；`report_outcome`、`close_unseen` 用 `finished_ran`）、`crates/agent/src/turn/exec_tests.rs`（verify 回合測試；取消呼叫的 step 斷言）、`docs/INVARIANTS.md`（INV-step-2 更新、INV-step-3 新增）。</p>
<p><b>決定</b>：(1) 只有真的跑過的呼叫才會成為 verify 的依據；被拒絕、被取消的 act 不算，否則 verify 會指向一次從未發生的改動。(2) `criterion_ids` 目前是工作筆記裡所有驗收條件（`c1`…`cn`）的全部，不區分哪一條與這一步有關：判斷哪一條相關需要語意，這一版不做。(3) `depends_on` 只指向最近的同目標 act，不是完整依賴圖。(4) `criterion_ids` 每次呼叫都讀一次工作筆記（資料庫一次查詢，不呼叫模型）。(5) `turn.rs` 加上欄位後剛好 500 行（限制是 500），之後再加東西要先拆 `turn.rs`。</p>
<p><b>舊版對照</b>：無（主計畫 S-6）。</p>
<p><b>驗證</b>：`every_call_says_whether_it_only_looks_or_acts` 通過（kind observe／act）；`a_read_of_what_an_act_changed_is_a_verify_that_points_at_the_act` 通過（kind verify，depends_on 是 c1，evidence_refs 是 act 的 tool.finished 事件 seq）；`a_refused_call_is_denied_and_the_rest_of_the_step_is_cancelled_unrun` 通過（被取消的 tool.call 帶 step）；core `steps` 測試 5 條通過（含屬性）；`cargo test -p anybot-agent` 440 通過、7 忽略；`cargo test -p anybot-core` 102 通過；`make check-fast` 通過（invariants 64 條，loop core 500 行）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-s6-step-rest-30d5）</p>

## 待搬：Master Plan M2 (S-7，第一步) — 進展分類（影子模式，只記錄）

**狀態**：每個真的跑過的呼叫在 `tool.finished` 帶 `progress`（`class` 與 `new`）。class 是 advanced／exploring／no_progress／unknown／failed，只記錄，不影響迴圈（影子模式）。是否用它改迴圈要等記錄的資料夠了再決定。票不設 2。

<p><b>改了</b>：`crates/core/src/evidence.rs`（新增：`normalize` 去掉時間、日期、耗時，`fingerprint`，`Progress`，`progress`）、`crates/core/src/evidence/props_tests.rs`（屬性：時間和空白不會讓結果變成新的）、`crates/core/src/lib.rs`（`pub mod evidence`）、`crates/core/src/events/kinds.rs`（`tool.finished` 選填 `progress`）、`crates/agent/src/turn/step_log.rs`（`progress_of`，回合內已見過的結果集合）、`crates/agent/src/turn/exec.rs`（`finished_with` 在 `ran` 時寫 `progress`）、`crates/agent/src/turn/exec_tests.rs` 與新檔 `crates/agent/src/turn/exec_tests/steps_tests.rs`（步驟相關測試搬出，檔案回到 500 行以下）、`web/src/lib/generated/events.ts`（`make gen-types`）、`docs/INVARIANTS.md`（INV-prog-1）。</p>
<p><b>決定</b>：(1) `new` 只看 `done` 的結果，且用正規化後的指紋；失敗或被停止的結果不算新。(2) 只有真的跑過的呼叫才有 `progress`。(3) 分類規則：Deliver 永遠算 advanced；Act／Verify 有新結果是 advanced，沒新結果是 no_progress；Observe 有新結果是 exploring，沒有是 no_progress。(4) 影子模式：這一版不改迴圈，`looping/stuck.rs` 也不動。</p>
<p><b>舊版對照</b>：無（主計畫 S-7）。</p>
<p><b>驗證</b>：修之前：`a_look_that_says_what_an_earlier_one_said_makes_no_progress` 失敗（沒有 `progress`，紅燈）。修之後：該測試通過；core `evidence` 測試 4 條通過（含屬性）；`cargo test -p anybot-agent turn::` 208 通過、6 忽略；`make check-fast` 通過（invariants 65 條）。</p>
<p><b>未做</b>：依進展分類改迴圈（要等影子資料）；`budget_ref`、`target_refs`；`prerequisite` 類別。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M1 (T-2，第一步) — Provider 邊界正規化 Usage（不重複計快取）

**狀態**：`Usage` 在 provider 邊界統一正規化為 `input`（未命中快取）＋`cache_read`＋`cache_write`，新增 `Usage::input_total()`；OpenAI SSE 的 `prompt_tokens` 已含 `cached_tokens`，正規化後 `input = prompt_tokens.saturating_sub(cache_read)`，不再在 `Estimator` 重複計入快取；圖像拒絕重試前若已有 usage 也先累加不遺漏。票不設 2。

<p><b>改了</b>：`crates/provider/src/types.rs`（`Usage::input_total` 與文件說明）、`crates/provider/src/openai/sse.rs`（`usage_of` 正規化 `input`）、`crates/provider/src/openai/sse_tests.rs`（更新既有斷言並新增 `openai_cached_tokens_are_not_double_counted_in_input_total`）、`crates/agent/src/turn/call.rs`（`add_usage` 改用 `u.input_total()`；`attempt` 圖像重試前保留既有 usage）、`docs/INVARIANTS.md`（INV-usage-1）。</p>
<p><b>決定</b>：把正規化放在 provider 邊界，讓 OpenAI 與 Anthropic 的 `Usage` 語意一致（`input` 一律是未命中快取），避免上層每個消費者各自猜測 provider 語意。</p>
<p><b>舊版對照</b>：無（主計畫 T-2）。</p>
<p><b>驗證</b>：`cargo test -p anybot-provider sse` 25 通過；`cargo test -p anybot-agent turn::` 208 通過、6 忽略；`make check-fast` 通過（invariants 66 條）。</p>
<p><b>未做</b>：背景模型提問（`ask_text`、summary、verifier 等）的支線 accounting 與 `model.call` 欄位擴充。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M1 (T-3，第一步) — 任務級資源預算與帳本（BudgetLedger）

**狀態**：在 `crates/core/src/budget.rs` 建立純資料的 `ResourceBudget`（分層預設 `simple`／`tool_task`／`goal`）、`BudgetUsed`、`BudgetExhausted` 與 `BudgetLedger`（`reserve`、`reconcile`、`restore`）。尚未接到 `Turn` 的主迴圈與支線呼叫。票不設 2。

<p><b>改了</b>：`crates/core/src/budget.rs`（新增）、`crates/core/src/budget/props_tests.rs`（屬性測試：任何 reserve/reconcile 序列不超呼叫上限且總用量等於實際用量）、`crates/core/src/lib.rs`（`pub mod budget`）、`docs/INVARIANTS.md`（INV-budget-1）。</p>
<p><b>決定</b>：先在 `core` 做純型別與帳本邏輯（無 IO、無 serde 依賴），讓主迴圈、支線與重啟恢復都能共用同一個帳本。</p>
<p><b>舊版對照</b>：無（主計畫 T-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core budget` 3 通過（含屬性）；`make check-fast` 通過（invariants 67 條）。</p>
<p><b>未做</b>：將 `BudgetLedger` 接到 `Turn` 與背景支線呼叫，並在 `turn.ended`／`loop.paused` 持久化與恢復。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M1/M2 (T-3，第二步) — 將 BudgetLedger 接入 Turn 主迴圈

**狀態**：`StepLog` 持有任務級 `BudgetLedger`（預設 `ResourceBudget::tool_task()`）與 `no_progress_streak`；`Turn::call_models` 每次主模型呼叫前先 `reserve_main_call`、完成後 `reconcile_call`，預算耗盡時直接以 `ModelEnd::Stopped` 安全停止，不假稱完成，也不增加 `turn.rs`／`machine.rs` 行數。票不設 2。

<p><b>改了</b>：`crates/agent/src/turn/step_log.rs`（`StepLog::with_budget`、`reserve_main_call`、`reconcile_call`、`no_progress_streak` 與單元測試）、`crates/agent/src/turn/start.rs`（以 `ResourceBudget::tool_task()` 初始化 `StepLog`）、`crates/agent/src/turn/call.rs`（主模型呼叫前後 reserve 與 reconcile，超額即停）。</p>
<p><b>決定</b>：把帳本放在既有的 `StepLog` 裡，避開 `turn.rs`＋`machine.rs` 500 行的硬上限；超額回傳 `ModelEnd::Stopped` 讓回合安全結束而不假稱完成。</p>
<p><b>舊版對照</b>：無（主計畫 T-3、T-7）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent step_log` 2 通過；`cargo test -p anybot-agent turn::` 208 通過、6 忽略；`make check-fast` 通過。</p>
<p><b>未做</b>：支線呼叫（summary、verifier、vision）的共用扣帳與重啟後從事件重建已消耗預算。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M1 (T-2，第二步) — 背景模型提問保留 Usage（ask_text_with_usage）

**狀態**：在 `crates/agent/src/looping/context.rs` 新增 `ask_text_with_usage`，收集 `ModelEvent::Usage` 並以 `Option<Usage>` 回傳（未知回 `None`，不捏造 0），`ask_text` 委派給它，供 summary、verifier、ask 等支線呼叫對帳。票不設 2。

<p><b>改了</b>：`crates/agent/src/looping/context.rs`（新增 `ask_text_with_usage`，`ask_text` 改為呼叫它）。</p>
<p><b>決定</b>：保持 `ask_text` 簽名不變以相容所有呼叫端，新增 `ask_text_with_usage` 讓支線可逐步接上共用預算與事件記錄。</p>
<p><b>舊版對照</b>：無（主計畫 T-2）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent looping::context` 3 通過；`make check-fast` 通過。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M2/M3 (R-C.1 + R-D.1) — 確定性風險分級與崩潰恢復狀態機

**狀態**：在 `crates/core/src/risk.rs` 建立確定性風險分級（`R0`／`R1`／`R2`／`R3`，`INV-risk-1`），在 `crates/core/src/op_state.rs` 建立有副作用操作的崩潰恢復規則（`OpState`／`RecoveryAction`，`INV-op-1`），皆附單元與 `proptest` 屬性測試。票不設 2。

<p><b>改了</b>：`crates/core/src/risk.rs`、`crates/core/src/risk/props_tests.rs`、`crates/core/src/op_state.rs`、`crates/core/src/op_state/props_tests.rs`、`crates/core/src/lib.rs`、`docs/INVARIANTS.md`（INV-risk-1、INV-op-1）。</p>
<p><b>決定</b>：先在 `core` 固定純規則與不變量，讓 gate、recover、flows 與 remote 共用同一套風險分級與崩潰恢復判定，不另建平行引擎。</p>
<p><b>舊版對照</b>：無（主計畫 R-5 Slice C、R-6 Slice D）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core` 113 通過；`make check-fast` 通過（invariants 69 條）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M3 (T-4，第一步) — 工具定義固定排序以維持 Prefix Cache 穩定

**狀態**：`Turn::tool_defs` 固定依工具名稱字典序排序，確保跨步驟與重試時 prompt prefix 穩定，不因工具註冊順序變動破壞 provider prefix cache；並同步更新 `openai::tests::usage_is_reported` 反映正規化後的 `input`（`12 - 4 = 8`）。票不設 2。

<p><b>改了</b>：`crates/agent/src/turn/call.rs`（`tool_defs` 依 `name` 排序）、`crates/agent/src/turn/exec_tests/steps_tests.rs`（`tool_defs_are_sorted_by_name_for_prefix_cache_stability`）、`crates/provider/src/openai/tests.rs`（更新 `usage_is_reported` 斷言）、`docs/INVARIANTS.md`（INV-tool-7）。</p>
<p><b>決定</b>：工具清單排序成本極低且不改變任何授權語意，先固定 prefix 穩定性。</p>
<p><b>舊版對照</b>：無（主計畫 T-4）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core` 113 通過、`cargo test -p anybot-provider` 173 通過、`cargo test -p anybot-agent` 443 通過（7 忽略）、`make check-fast` 通過（invariants 70 條）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-trust-context-30d5）</p>

## 待搬：Master Plan M2 (T-7／S-7.2) — 連續無進展觸發卡住提示與安全暫停

**狀態**：將 `StepLog` 追蹤的 `no_progress_streak` 接到 `Tracker`（`stuck_no_progress`）：即使模型換不同參數、工具回傳不同時間戳，只要連續 `stuck_count` 次沒有新證據，就會觸發換方法提示，再無進展則安全暫停。票不設 2。

<p><b>改了</b>：`crates/agent/src/looping/stuck.rs`（`no_progress` 欄位、`set_no_progress`、`stuck_no_progress` 判定）、`crates/agent/src/turn/step_log.rs`（`no_progress_streak`）、`crates/agent/src/turn/batch.rs`（同步 `no_progress_streak` 到 `Tracker`）、`crates/agent/src/turn/exec_tests/steps_tests.rs`（`repeated_no_progress_with_varying_args_triggers_stuck_hint`）、`docs/INVARIANTS.md`（INV-prog-2）。</p>
<p><b>決定</b>：直接沿用既有的 `Tracker`（先 `Stuck::Change` 提示換方法，再 `Stuck::Ask` 暫停卡），不增加 `turn.rs`／`machine.rs` 行數，也不另建平行卡住機制。</p>
<p><b>舊版對照</b>：無（主計畫 T-7、S-10 反例 1）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent repeated_no_progress` 1 通過；`make check-fast` 通過（invariants 71 條）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-rest-30d5）</p>

## 待搬：Master Plan M1/M2 (R-C.2) — 權限閘 Judgement 接入確定性風險分級

**狀態**：在 `crates/gate/src/judge.rs` 新增 `Judgement::risk()`，透過 `anybot_core::risk::classify` 將每個權限判斷映射到 `R0`–`R3`：`Block`／`OwnData` 永遠為 `R3`，無法解析、無沙盒、錯誤、MCP 與 shell 指令永遠不自動降為低風險（至少 `R2`）。票不設 2。

<p><b>改了</b>：`crates/gate/src/judge.rs`（`Judgement::risk`）、`crates/gate/src/judge/tests.rs`（`judgement_risk_maps_broken_and_shell_to_r2_and_denied_to_r3`）、`docs/INVARIANTS.md`（INV-risk-2）。</p>
<p><b>決定</b>：直接掛在 `Judgement` 上，不更動既有權限模式與規則比對，確保所有 gate 呼叫端都能取得一致的風險分級。</p>
<p><b>舊版對照</b>：無（主計畫 R-5 Slice C）。</p>
<p><b>驗證</b>：`cargo test -p anybot-gate` 155 通過；`make check-fast` 通過（invariants 72 條）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-rest-30d5）</p>

## 待搬：Master Plan M1–M3 補齊 — Permit 機器綁定驗證、StepLog 追蹤 OpState 與主／支線共用預算

**狀態**：補齊三項 M1–M3 驗證與接入：(1) `crates/gate/src/permit.rs` 明確驗證 `args.machine` 變更後舊 permit 失效；(2) `crates/agent/src/turn/step_log.rs` 追蹤每個呼叫的 `OpState`（`Admitted` → `Observed`／`Unknown`，`INV-op-2`）；(3) 驗證主模型與支線模型共用同一個 `BudgetLedger` token 上限（`INV-budget-2`）。票不設 2。

<p><b>改了</b>：`crates/gate/src/permit.rs`（`machine` 變更負向測試）、`crates/agent/src/turn/step_log.rs`（`op_states` 生命週期與主／支線共用預算測試）、`docs/INVARIANTS.md`（INV-budget-2、INV-op-2）。</p>
<p><b>決定</b>：直接沿用既有的 HMAC-SHA256 permit 與 `StepLog`，不新增額外資料表或平行狀態機。</p>
<p><b>舊版對照</b>：無（主計畫 R-C、R-D、T-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-gate permit` 9 通過；`cargo test -p anybot-agent step_log` 4 通過；`make check-fast` 通過（invariants 74 條）。</p>
<p><b>commit</b>：見 PR（分支 cursor/m1-m3-finish-30d5）</p>

## 待搬：Master Plan M4 (U-3，第一步) — 確定性 PresentationPolicy（主動 UI 策略）

**狀態**：在 `crates/core/src/presentation.rs` 建立無需額外模型呼叫的確定性 `PresentationPolicy`（`PresentationMode`、`SuggestedKind`、`decide`），遵守硬規則：client 不支援 UI、明確要求純文字、`Text` 模式未要求 UI 時一律回退純文字，且沒有真實結構化資料時絕不建議 `Chart`／`DataTable`。票不設 2。

<p><b>改了</b>：`crates/core/src/presentation.rs`、`crates/core/src/presentation/props_tests.rs`、`crates/core/src/lib.rs`、`docs/INVARIANTS.md`（INV-ui-1）。</p>
<p><b>決定</b>：先在 `core` 固定純規則與不變量，讓 `agent` 的 prompt 與回覆檢查都能共用同一套決策。</p>
<p><b>舊版對照</b>：無（主計畫 M4 U-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core presentation` 2 通過（含屬性）；`make check-fast` 通過（invariants 75 條）。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5（M4–M6 合併分支，尚不開 PR）</p>

## 待搬：Master Plan M4 (U-3，影子) — 回覆檢查寫入 presentation.decided、T-7 無進展改回只記錄

**狀態**：每次回覆檢查時記錄一筆 `presentation.decided`（影子，不改畫面、不加模型呼叫）；同時把 T-7 的「連續無進展暫停迴圈」改回只記錄（`no_progress` 不再進 `Tracker.stuck()`），因為它讓五個既有測試失敗，且違反「先影子、後調迴圈」。票不設 2。

<p><b>改了</b>：`crates/agent/src/turn/reply/presentation.rs`（新）與其 `tests.rs`、`crates/agent/src/turn/reply/check.rs`、`crates/agent/src/turn/reply.rs`、`crates/core/src/events/kinds.rs`（`presentation.decided`）、`web/src/lib/generated/events.ts`（重新產生）、`crates/agent/src/looping/stuck.rs`（移除 `no_progress`）、`crates/agent/src/turn/batch.rs`、`crates/agent/src/turn/step_log.rs`（移除 `no_progress_streak`）、`crates/agent/src/turn/exec_tests/steps_tests.rs`（改寫 INV-prog-2 測試）、`crates/agent/src/turn/tests.rs`（事件序列濾掉 `presentation.decided`）、`crates/agent/src/turn/context_tests.rs`／`go_on_tests.rs`／`test_support/scripted.rs`（`Probe::counted`）、`docs/INVARIANTS.md`（INV-prog-2 改寫）。</p>
<p><b>決定</b>：T-7 的暫停行為是 PR #28 已出貨的行為，這次回退為只記錄，屬於行為變更，需在 PR 說明中標出。影子資料累積後再決定是否接回 `Tracker`。</p>
<p><b>舊版對照</b>：無（主計畫 M4 U-3、T-7）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent -p anybot-core` 447＋115 通過；`make check-fast` 通過（invariants 76 條）。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5（M4–M6 合併分支，尚不開 PR）</p>

## 待搬：Master Plan M3 (T-6 / T-3) — 摘要超長單行安全切分、chunk 失敗不吞資料、支線摘要納入共用預算

**狀態**：完成 T-6 與 T-3 補齊：`looping/context.rs` 的 `chunks()` 對超長單行在字元邊界安全切分（不超過 `CHUNK_CHARS`、不丟字），`summarize_with_usage` 在任一 chunk task 失敗時回傳錯誤不吞資料，並累計所有 chunk 與 merge 呼叫的 `Usage`；`turn/context.rs` 在套用摘要時呼叫 `record_aux_usage` 將支線摘要用量計入同一個 `BudgetLedger`。票不設 2。

<p><b>改了</b>：`crates/agent/src/looping/context.rs`、`crates/agent/src/looping.rs`、`crates/agent/src/looping/summary_tests.rs`、`crates/agent/src/turn/context.rs`、`crates/agent/src/turn/step_log.rs`、`docs/INVARIANTS.md`（INV-ctx-1）。</p>
<p><b>決定</b>：保留原本 `summarize` 給 `control.rs` 相容，主 turn 路徑改走 `summarize_with_usage` 讓支線 token 進同一個 `BudgetLedger`。</p>
<p><b>舊版對照</b>：無（主計畫 M3 T-6、T-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent looping::` 14 通過；`make check-fast` 通過（invariants 77 條）。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5</p>

## 待搬：Master Plan M3 (R-D) — 重啟復原將未完成工具標記 op_state 與確定性 recovery 動作

**狀態**：`crates/agent/src/agent/recover.rs` 的 `unfinished_tools` 接入 `anybot_core::op_state::{OpState, recovery_action}`，已開始未結束標 `unknown` + `reconcile_or_ask_human`，未開始標 `requested` + `safe_to_dispatch`，保留原有 `name`、`state` 相容。票不設 2。

<p><b>改了</b>：`crates/agent/src/agent/recover.rs`、`docs/INVARIANTS.md`（INV-op-3）。</p>
<p><b>決定</b>：不另建平行復原狀態機，直接在既有 `turn.ended.resume` 欄位附上確定性 `op_state` 與 `recovery`。</p>
<p><b>舊版對照</b>：無（主計畫 M3 R-D）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent agent::recover` 2 通過；`make check-fast` 通過（invariants 78 條）。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5</p>

## 待搬：Master Plan M4 (U-3/U-5) — 註冊 presentation 與 ui.surface 事件並同步前端型別

**狀態**：在 `crates/core/src/events/kinds.rs` 註冊 `presentation.rendered`、`presentation.fallback`、`ui.surface.created`、`ui.surface.updated`、`ui.surface.removed`、`ui.action.recorded` 六種事件，並執行 `make gen-types` 同步更新 `web/src/lib/generated/events.ts`。票不設 2。

<p><b>改了</b>：`crates/core/src/events/kinds.rs`、`web/src/lib/generated/events.ts`。</p>
<p><b>決定</b>：所有 UI 狀態與動作事件統一走既有 `core/events` 註冊表與 `make gen-types`，不另造第二套事件匯流排。</p>
<p><b>舊版對照</b>：無（主計畫 M4 U-3、U-5）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core events` 通過；`make check-fast` 通過。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5</p>

## 待搬：Master Plan M4 (U-4/U-6) — 前端 UI Surface 安全驗證器與純函數本地互動引擎

**狀態**：在 `web/src/lib/uiSurface.ts` 建立前端白名單 `validateSurfaceClient`、零模型呼叫的純函數試算引擎 `evaluateCalculator`（`loan_payment`、`compound_interest`、`percentage`，無 `eval`）與表格本地即時篩選／排序 `queryTableRows`，附完整 Vitest 單元測試。票不設 2。

<p><b>改了</b>：`web/src/lib/uiSurface.ts`、`web/src/lib/uiSurface.test.ts`。</p>
<p><b>決定</b>：所有本地互動（slider/試算/排序/篩選）皆為純函數同步運算，零模型呼叫、零外部副作用，且與後端 `anybot_core::ui_surface` 遵守同一份白名單與安全規則。</p>
<p><b>舊版對照</b>：無（主計畫 M4 U-4、U-6）。</p>
<p><b>驗證</b>：`vitest run src/lib/uiSurface.test.ts` 4 通過；`make check-fast` 通過。</p>
<p><b>commit</b>：見分支 cursor/m4-m6-ui-workspace-30d5</p>

## 待搬：Master Plan M3 (R-D) — 派送路徑接上「未見結果的操作不重送」

**狀態**：R-D 的復原判斷之前只寫進 `turn.ended.resume`，沒有任何派送路徑讀它。這次把它接進 `crates/agent/src/turn/exec.rs` 的 `refused_before_gate`：同一對話中較早一輪開始過、沒有 `tool.finished` 的非唯讀操作（同名、同參數），新呼叫直接以 `failed` 拒絕，不再執行（`INV-op-4`）。唯讀操作不受影響。票不設 2。

<p><b>改了</b>：`crates/agent/src/turn/exec/unresolved.rs`（新）與 `unresolved/tests.rs`（新）、`crates/agent/src/turn/exec.rs`（抽出 `refused_before_gate`，把 `admit` 拆到符合 80 行限制）、`crates/agent/src/words.rs`（`UNRESOLVED_REFUSED`）、`crates/agent/src/turn.rs`（移除一行 mod，因為迴圈核心超過 500 行）、`docs/INVARIANTS.md`（INV-op-4）。</p>
<p><b>決定</b>：比對依名稱與正規化後的參數，不依 call id（模型的 id 在不同輪可能重複）。判斷以事件的 seq 為準：只有開始之後沒有結果才算未解。只擋非 `read`，`Tool::kind()` 為 None 的一律視為非唯讀。</p>
<p><b>舊版對照</b>：無（主計畫 R-D、D1）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent turn::exec::unresolved` 3 通過；`cargo test -p anybot-agent` 451 通過、7 忽略；`cargo clippy -p anybot-agent --all-targets -D warnings` 通過；`make check-fast` 通過。</p>
<p><b>未做</b>：沒有 reconcile 流程（讓使用者或外部狀態確認結果後解除鎖定）；目前是每次掃描整個對話的事件，長對話的成本尚未量測。</p>

## 待搬：Master Plan M3 (R-C) — 權限閘真實決策接上風險分級記錄與防呆

**狀態**：依使用者決定（選項 a），明確允許規則與「全部允許」模式視為授權，不改變既有放行結果；將 `Judgement::risk()` 接進真實 `PermissionGate::decide()`、`gate.decided` 與 `gate.asked` 事件，並對非「全部允許」、非延遲、非唯讀/block_only 的無規則 R2 加上防呆轉為詢問（`INV-risk-3`）。

<p><b>改了</b>：`crates/gate/src/judge.rs`（`Judgement.deferred`、空動作不靜默放行）、`crates/gate/src/lib.rs`（`decide` R2 防呆）、`crates/gate/src/logged.rs`（`gate.decided` 記 `risk`）、`crates/gate/src/ask.rs`（`gate.asked` 記 `risk`）、`crates/gate/src/risk_tests.rs`（新，3 個端對端測試）、`crates/core/src/events/kinds.rs` + `web/src/lib/generated/events.ts`（`risk` 選填欄位）、`docs/INVARIANTS.md`（新增 `INV-risk-3`、修正 `INV-op-4` 路徑）。</p>
<p><b>決定</b>：採選項 a（明確允許規則與「全部允許」模式算授權，R2 記在日誌與卡片上不改變放行結果；只有無規則且非延遲非唯讀的 R2 才轉詢問）。</p>
<p><b>舊版對照</b>：無（主計畫 R-C）。</p>
<p><b>驗證</b>：`cargo test -p anybot-gate` 158 通過；`make check-fast` 通過（84 invariants）。</p>

## 待搬：Master Plan M4 (U-4/U-5/U-6) — 原生 UI Surfaces API 持久化、動作分派與前端渲染器

**狀態**：將 M4 原生宣告式 UI surface 接進真實 HTTP API 與前端元件。後端以事件表（`ui.surface.created`、`ui.surface.updated`、`ui.surface.removed`、`ui.action.recorded`、`presentation.rendered`、`presentation.fallback`）作為唯一正本投影，前端新增 `UiSurfaceView` 元件與 `uiSurfacesApi`，支援零模型呼叫的本地試算表計算與表格篩選/排序，並在 `#/design` 展示（`INV-ui-4`）。

<p><b>改了</b>：`crates/core/src/ui_surface/parse.rs`（新，`from_json` 解析與嚴格驗證）、`crates/core/src/ui_surface.rs`、`crates/core/src/events/kinds.rs` + `web/src/lib/generated/events.ts`（`ui.action.recorded` 加 `opt("payload", Any)`）、`crates/server/src/api/ui_surfaces.rs`（新）與 `ui_surfaces/tests.rs`（新，3 個端對端 HTTP 測試）、`crates/server/src/api.rs`、`web/src/lib/api/uiSurfaces.ts`（新）、`web/src/ui/UiSurfaceView.tsx` + `UiSurfaceView.css` + `UiSurfaceView.test.tsx`（新）、`web/src/ui/DesignRich.tsx`、`docs/INVARIANTS.md`（新增 `INV-ui-4`）。</p>
<p><b>決定</b>：surface 狀態直接從 thread 事件表投影，不建第二套資料表，確保重整/歷史/即時一致；不合法 spec 回 400 並寫入 `presentation.fallback`；動作分派驗證 revision（防 stale action，409）與 `external_effect` 明確確認（403）。</p>
<p><b>舊版對照</b>：無（主計畫 M4 U-4/U-5/U-6）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core ui_surface` 4 通過；`cargo test -p anybot-server ui_surfaces` 3 通過；`vitest run src/ui/UiSurfaceView.test.tsx src/lib/uiSurface.test.ts` 7 通過；`make check-fast` 通過（85 invariants）。</p>

## 待搬：Master Plan M5 (U-7 / W-2 / W-3) — AG-UI 端點與筆記版本鎖／可攜 Markdown 匯出接線

**狀態**：將 M5 的 AG-UI 事件映射與知識筆記版本控制／可攜匯出接進真實 HTTP API 並完成端對端測試。

<p><b>改了</b>：`crates/server/src/api/ag_ui.rs`（新，`GET /api/ag-ui/threads/{id}/events`，支援 JSON 與 SSE）與 `ag_ui/tests.rs`（新）、`crates/server/src/api/memory.rs`（`PUT /api/memory/{id}` 支援 `expected_revision` 衝突回 409、`GET /api/memory/{id}/export` 匯出帶 YAML frontmatter Markdown、`GET /api/memory/{id}` 回傳 `revision`）、`crates/server/src/api/memory/tests.rs`、`crates/server/src/api.rs`、`docs/INVARIANTS.md`（新增 `INV-agui-2`、`INV-note-2`）。</p>
<p><b>決定</b>：AG-UI 端點直接投影 AnyBot 事件表（不改動原生 SSE、非 done 的 `turn.ended` 絕不輸出 `RUN_FINISHED`）；筆記版本以 `memory_versions` 長度為基準檢查 `expected_revision`，衝突一律 409 不靜默覆蓋。</p>
<p><b>舊版對照</b>：無（主計畫 M5 U-7、W-2、W-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-server api::ag_ui` 1 通過；`cargo test -p anybot-server api::memory::tests::note_update_enforces_expected_revision_and_exports_portable_markdown` 1 通過；`make check-fast` 通過（87 invariants）。</p>

## 待搬：Master Plan M6 (R-8 / R-9) — 證據彙總與規則消融評估 API 接線

**狀態**：將 M6 的證據驅動反思彙總與規則消融評估接進真實 HTTP API 並完成端對端測試（`INV-ablation-2`）。

<p><b>改了</b>：`crates/server/src/api/ablation.rs`（新，`POST /api/governance/ablation/evaluate` 與 `GET /api/governance/evidence/summary?thread={id}`）與 `ablation/tests.rs`（新，2 個端對端測試）、`crates/server/src/api.rs`、`docs/INVARIANTS.md`（新增 `INV-ablation-2`）。</p>
<p><b>決定</b>：`hard` 規則一律回 403 拒絕停用；`soft`/`observe` 規則依真實證據樣本與關鍵回歸數判定並標記 `requires_review: true`（不自動發布）；證據彙總直接讀取事件表中的回合、工具、權限風險與呈現事件。</p>
<p><b>舊版對照</b>：無（主計畫 M6 R-8、R-9）。</p>
<p><b>驗證</b>：`cargo test -p anybot-server api::ablation` 2 通過；`make check-fast` 通過（88 invariants）。</p>

## 待搬：Master Plan M3 (R-D) — 人工 Reconcile 解除鎖定流程

**狀態**：補齊 R-D 未完成操作的人工 reconcile 流程：新增 `op.reconciled` 事件、`GET /api/threads/{id}/ops/unresolved` 與 `POST /api/threads/{id}/ops/reconcile`，並在 `crates/agent/src/turn/exec/unresolved.rs` 讀取 `op.reconciled` 以在人工確認後安全解除重試鎖定（`INV-op-5`）。

<p><b>改了</b>：`crates/core/src/events/kinds.rs` + `web/src/lib/generated/events.ts`（`op.reconciled`）、`crates/agent/src/turn/exec/unresolved.rs` + `tests.rs`、`crates/server/src/api/ops.rs`（新）+ `ops/tests.rs`（新）、`crates/server/src/api.rs`、`docs/INVARIANTS.md`（新增 `INV-op-5`）。</p>
<p><b>決定</b>：reconcile 支援 `observed` 與 `not_run` 兩種狀態，驗證該 call id 必須確實處於未解決清單才寫入 `op.reconciled`，重複 reconcile 回 404。</p>
<p><b>舊版對照</b>：無（主計畫 R-D）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent turn::exec::unresolved` 4 通過；`cargo test -p anybot-server api::ops` 1 通過；`make check-fast` 通過（89 invariants）。</p>

## 待搬：Master Plan M4 (U-3/U-5) — 對話頁掛載 UiSurfaceView 與自動呈現閉環

**狀態**：回答完成時，若回答含 ```anybot-ui 區塊，後端以零額外模型呼叫驗證並寫入 `ui.surface.created` 與 `presentation.rendered`，非法 spec 降級為 `presentation.fallback` 不擋回答（`INV-ui-5`）；對話頁 `ChatView` 掛載 `ThreadSurfaces`，從 `/api/threads/{id}/surfaces` 投影渲染並把動作回寫 `ui.action.recorded`。

<p><b>改了</b>：`crates/agent/src/turn/reply/presentation.rs`（`extract_ui_block` 與閉環）、`crates/agent/src/turn/reply/presentation/tests.rs`（3 個測試）、`web/src/features/chat/ThreadSurfaces.tsx`（新）與 `ThreadSurfaces.test.tsx`（新）、`web/src/features/chat/ChatView.tsx`（掛載，以 `key` 依 thread 與 lastSeq 重抓）、`docs/INVARIANTS.md`（新增 `INV-ui-5`）。</p>
<p><b>決定</b>：閉環只看回答中明確的 `anybot-ui` 區塊，不另外請模型生成 UI，符合「不額外呼叫模型」；自動 surface 目前不做 revision 衝突比對（每次回答都是新 surface_id 或由模型指定）。</p>
<p><b>舊版對照</b>：無（主計畫 U-3）。</p>
<p><b>驗證</b>：`cargo test -p anybot-agent turn::reply::presentation` 3 通過；`vitest run ThreadSurfaces.test.tsx ChatView.test.tsx` 15 通過；`make check-fast` 通過（90 invariants）。</p>

## 待搬：Master Plan M4 (U-3/U-10) — 60 題自然提問評測與真實 Grok 對照報告

**狀態**：完成 60 題自然提問評測題庫（11 類，每類 ≥ 5 題，分 tuning/holdout）並在使用者授權下以 `grok-4.20-0309-non-reasoning` 完成真實兩組對照評測（報告在 `target/ui-eval/`）。

<p><b>改了</b>：`crates/agent/tests/presentation_eval.rs`、`crates/agent/tests/presentation_eval/cases.rs`、`cases_a.rs`、`cases_b.rs`。</p>
<p><b>決定</b>：付費模型測試依 AGENTS.md 命名為 `paid_xai_presentation_eval_60` 並標 `#[ignore]`，平常 `cargo test` 跑離線 manifest + `PresentationPolicy` 檢查。</p>
<p><b>舊版對照</b>：無（主計畫 U-3 / U-10）。</p>
<p><b>驗證</b>：離線測試通過；真實 Grok 60 題對照：Baseline A（被動 prompt）0 errors、UI emitted 0/33；Guided B（Rich prompt + schema_version: 1）0 errors、UI emitted 13、Schema valid 12/13（92.3%，1 筆自動降級 fallback）、text_preference 違規 0/6、missing_data 違規 1/6（印證需保留確定性後端 policy）。`make check-fast` 通過。</p>

## 待搬：Master Plan M6 (R-9) — 離線規則消融 A/B 重播引擎與 API

**狀態**：完成確定性離線 A/B 重播引擎 `replay_ablation` 與 `POST /api/governance/ablation/replay`（`INV-ablation-3`）：固定 fixture 可重複重播、不執行外部副作用、保護 `hard` 規則（403）、任何 holdout/baseline 回歸即保留規則。

<p><b>改了</b>：`crates/core/src/rule_ablation/replay.rs`（新）、`crates/core/src/rule_ablation.rs`、`crates/server/src/api/ablation.rs`（新增 `/governance/ablation/replay`）、`crates/server/src/api/ablation/tests.rs`、`docs/INVARIANTS.md`（新增 `INV-ablation-3`）。</p>
<p><b>決定</b>：離線重播只消費脫敏的固定 fixture 結果，不碰外部副作用、不用真秘密、不預設打付費模型；產生 `removal_candidate` 一律帶 `requires_review: true`，不自動停用規則。</p>
<p><b>舊版對照</b>：無（主計畫 R-9）。</p>
<p><b>驗證</b>：`cargo test -p anybot-core rule_ablation` 4 通過；`cargo test -p anybot-server api::ablation` 3 通過；`make check-fast` 通過（91 invariants）。</p>

## 待搬：M4–M6 部分完成狀態（使用者 12-13 指示：先完成部分）

**狀態**：部分完成，**未結案**。M4–M6 不標為完成；等有 husky 的環境跑完整 `make check-all` 並全綠後才結案。

<p><b>已完成</b>：R-D 人工 reconcile（`INV-op-5`）；對話頁 `UiSurfaceView` 掛載與自動呈現閉環（`INV-ui-5`，含 `web/e2e/ui-surface.spec.ts`）；60 題自然提問評測與真實 Grok 兩組對照（`target/ui-eval/`）；M6 離線 A/B 重播（`INV-ablation-3`）。</p>
<p><b>未完成／阻礙</b>：本機沒有 husky 的 `husky.url`／`husky.key`，依賴 husky 的真測試與 e2e 規格會失敗；`expand.spec.ts` 的 `desktop-post-log-bot-filter covers its neighbour` 既有失敗；真桌面與覆蓋率未在本機跑；PR CI 狀態查無資料。</p>
<p><b>PR</b>：https://github.com/igs170911/AnyBot/pull/32</p>

## 待搬：Master Plan M4 (U-5/U-6) — 互動核心（冪等性、禁止 client 偽造確認、history/live 投影一致）

**狀態**：完成 U-5 前端確定性投影 reducer（重複 seq 去重、亂序事件保護）與 U-6 動作 API 冪等性與安全強化（`INV-ui-6`）。

<p><b>改了</b>：`crates/server/src/api/ui_surfaces.rs`（`client_action_id` 冪等重播與 409 衝突、`external_effect` 永遠回 403 不接受 client 自報 `confirmed=true`）、`crates/server/src/api/ui_surfaces/tests.rs`、`web/src/lib/uiSurfaceProject.ts`（新）與 `uiSurfaceProject.test.ts`（新）、`docs/INVARIANTS.md`（更新 `INV-ui-4`、新增 `INV-ui-6`）。</p>
<p><b>決定</b>：`external_effect` 動作一律禁止由前端 `confirmed: true` 直通，強制必須走既有 PermissionGate；相同 `client_action_id` + 相同 payload 回傳原 `seq` 且 `idempotent_replay: true`，不同 payload 回 409。</p>
<p><b>舊版對照</b>：無（主計畫 U-5 / U-6）。</p>
<p><b>驗證</b>：`cargo test -p anybot-server api::ui_surfaces` 4 通過；`vitest run src/lib/uiSurfaceProject.test.ts` 1 通過；`make check-fast` 通過（92 invariants）。</p>

## 待搬：Master Plan M5 (U-7～U-9、W-4) 第二批 — 審核與缺口盤點（Leantime 連不上：http://10.0.0.25:8090 不通）

**狀態**：第二批只完成 U-8 的安全審核；U-7 已在 main（前面的提交），U-9 與 W-4 還缺規格，票不設 2、不假裝完成。規格頁（wiki 19／20）連不上，沒有依據的部分不猜，寫在下面「卡住」。

<p><b>改了</b>：`crates/server/src/api/mcp/app_tests.rs`（新測試 `a_sandboxed_screen_cannot_spoof_the_persons_yes`）、`docs/INVARIANTS.md`（新增 `INV-mcp-1`）。</p>
<p><b>決定</b>：MCP App 的 `app/call` 會把 `confirmed` 交給工具呼叫。審核結果：沙箱 iframe 是 `sandbox="allow-scripts"`（不同源），它的寄出請求帶 `Origin: null`；`auth/guard.rs` 的 `same_origin` 對有 `Origin` 而不同源的寫入一律 403，session cookie 是 `SameSite=Strict`，所以 iframe 無法直接偽造 `confirmed`。`confirmed` 只能經由宿主頁的同源確認對話框送出。這次不改程式，只把這個保證用測試和不變量釘住。</p>
<p><b>舊版對照</b>：無（主計畫 U-8）。</p>
<p><b>驗證</b>：`cargo test -p anybot-server api::mcp::app_tests` 4 通過（新測試在修改前就通過，代表既有行為正確，不是修 bug）；`node scripts/check-invariants.mjs` 93 條；`make check-fast` 通過。</p>
<p><b>未做／發現</b>：(1) 宿主頁的確認對話框只顯示工具名稱，不顯示參數，使用者在確認時看不到會寫入什麼；(2) `confirmed` 仍是請求欄位，非瀏覽器客戶端（有 session 的程式）可以直接送；如果要求「沒有人按確認就不執行」，要改成伺服器發的一次性核准憑證（和閘門的 permit 同樣的做法），這會改 API 合約，要先決定。</p>

<p><b>卡住（需要規格）</b>：(a) U-8 的 A2UI 橋接（最小原生目錄對應）：規格在 wiki 20，連不上，沒有依據不寫；(b) U-9「Save as note」聊天動作、Pages／Artifacts 的版本化格式與 source refs（附加式遷移）：目前 `pages.rs` 已有版本與還原，`note_export.rs` 已有帶 YAML frontmatter 的匯出（INV-note-1／2），但規格要的欄位與 fallback 行為看不到；(c) W-4 端對端（筆記 → 工作區 → 搜尋）：要先有 (b) 的確定格式。</p>
<p><b>給你驗收</b>：尚未。請確認 (1) 確認對話框要不要顯示參數，(2) 要不要改成伺服器核准憑證，(3) 能不能連上 Leantime 或給 wiki 20 的 A2UI 與 U-9 段落，我再接著做。</p>
<p><b>commit</b>：19c39bcc（測試與不變量）</p>

## 待搬：Master Plan M6 (R-8 F2) — 記憶反思 Curation checkpoint 與長對話分批處理（收尾）

**狀態**：補齊 M6 R-8 F2 的最後一個缺口（`INV-curate-1`）：區分模型回傳無效 JSON 與合法空陣列 `[]`，並將長對話改為從舊到新分批整理，避免截斷舊事件卻把 cursor 直接推進到最新位置而遺失未處理證據。

<p><b>改了</b>：`crates/memory/src/curate/apply.rs`（新增 `parse_checked`）、`crates/memory/src/curate.rs`（新增 `conversation_batch`、`curate_thread` 改用 `parse_checked` 與分批 cursor 推進）、`crates/memory/src/curate/tests.rs`（新增 `invalid_json_does_not_advance_cursor_and_long_threads_curate_in_batches`）、`docs/INVARIANTS.md`（新增 `INV-curate-1`，總計 94 條）。</p>
<p><b>決定</b>：保留原有 `parse` 與 `conversation` 介面給既有的 `journal.rs` 與外部呼叫相容；`curate_thread` 遇到無效 JSON 時回傳 `Ok(0)` 且不推進 cursor，`[]` 才推進 cursor；單則訊息超過上限仍至少處理一則避免卡死。</p>
<p><b>舊版對照</b>：無（主計畫 M6 R-8 F2）。</p>
<p><b>驗證</b>：`cargo test -p anybot-memory curate` 24 通過；`cargo test -p anybot-core rule_ablation` 4 通過；`cargo test -p anybot-server api::ablation` 3 通過；`make check-fast` 通過（94 invariants）。</p>

## 待搬 M5-U9.2 聊天存筆記來源（4，缺 Leantime API key）
<p><b>決定</b>：依 d43974d9 的 API 檢查既有聊天入口。驗收看來源欄位、搜尋、更新和匯出測試與 check-fast。缺規格的格式不推測，卡住記錄原因。</p>
<p><b>改了</b>：BotRow、messageOps、memoryApi 和 messageOps.test.ts。</p>
<p><b>舊版對照</b>：舊版路徑不存在。沿用目前回答版本的 seq 與 threadId。</p>
<p><b>驗證</b>：fast-check 修前縮到 (1,1) 仍缺兩欄，修後連 memoryApi 共 3 passed。check-fast: ok。</p>
<p><b>commit</b>：1b708908</p>

## 待搬 M5-U8.4 清理未使用型別（4）
<p><b>決定</b>：全庫查引用，保留自動產生的 API 契約。</p>
<p><b>改了</b>：web/src/lib/uiSurface.ts 刪除 DataOrigin、ActionKind。</p>
<p><b>舊版對照</b>：舊版不存在，沒有改變執行行為。</p>
<p><b>驗證</b>：uiSurface.test.ts 4 passed，check-fast: ok。狀態 2，給你驗收。</p>
<p><b>commit</b>：c052845d</p>

## 待搬 M5-U9.3 筆記匯出來源（4）
<p><b>決定</b>：依 core/note_export.rs 的 event:42 格式及 note_versions.message_seq 驗證編輯後的匯出。驗收看真 SQLite API 測試。</p>

## 待搬 M5-整理.1 平台死碼（4）
<p><b>決定</b>：env_value 只被 Linux accessibility_bus 呼叫，沿用相同的條件編譯。</p>
<p><b>改了</b>：screen 的 cua.rs、native/read.rs、native_act.rs、tests/computer_eval/main.rs。移除非 Linux 空實作，非 Linux 明確執行 Xvfb 情境會報所需平台。</p>
<p><b>舊版對照</b>：舊版不存在，依現有 xvfb_desk 的 Linux 限制。</p>
<p><b>驗證</b>：修前 dead_code、unused_async、E0433，修後 screen 153 passed，computer_eval 2 passed / 24 ignored，check-fast: ok。真桌面未驗。</p>
<p><b>commit</b>：30ef9f70</p>

### 待搬 M5-U9.3 結果
<p><b>改了</b>：server/src/api/memory.rs、memory/tests.rs。</p>
<p><b>舊版對照</b>：舊版不存在，從版本保留事件，依序號去重。</p>
<p><b>驗證</b>：修前 revision 2 的 source_refs: []，修後讀回 thread_id 42、seq 108，修改後匯出含 event:108，11 passed，check-fast: ok。</p>
<p><b>commit</b>：4b43c5da</p>

## 待搬 M5-整理.2 Debian 安裝測試（4）
<p><b>決定</b>：make check-all 的 4 個 install_sh 失敗都讀到了宿主 macOS。讓既有 Debian 測試資料明示 Linux，架構沿用宿主，不改實際安裝腳本。</p>
<p><b>改了</b>：crates/app/tests/install_sh.rs 的 Debian 測試環境。</p>
<p><b>舊版對照</b>：舊版不存在，保留 uname -m 的真實架構。</p>
<p><b>驗證</b>：修前 3 passed / 4 failed，修後 7 passed，check-fast: ok。給你驗收。</p>
<p><b>commit</b>：2d7dde3f</p>

## 待搬 M5-整理.3 macOS 瀏覽器（4）
<p><b>決定</b>：以現有實機測試的 Ctrl+A 全選語意為準。launch.rs 在 Mac 用宿主螢幕，只有其他平台指定 1920×1080。</p>

## 待搬 M5-整理.4 配對等待螢幕驅動（4）
<p><b>決定</b>：join 測試要求 5 秒內上線，實測 56.36 秒。先用 caps_now 回報已知狀態，保留主機要求重新檢查時的 caps_after_retry。</p>

### 待搬 M5-整理.3 結果
<p><b>改了</b>：browser/src/act/step.rs、browser/tests/web/identity.rs。</p>
<p><b>舊版對照</b>：無舊版，保留非 Mac 螢幕尺寸斷言。</p>
<p><b>驗證</b>：修前全選刪除仍為 old，Mac 螢幕為 1440×900，修後 Chromium 2 passed。check-fast: ok。給你驗收。</p>
<p><b>commit</b>：693efadc</p>

## 待搬 M5-整理.5 非 Linux 的沙盒提示測試（4）
<p><b>決定</b>：測試依 starts_with 的平台條件核對提示，不改沙盒行為。</p>

### 待搬 M5-整理.4、.5 結果
<p><b>改了</b>：server/src/hand.rs、app/tests/join.rs、provider/src/acp/sandbox.rs。</p>
<p><b>舊版對照</b>：無舊版。保留重新檢查與 Linux sandbox 失敗提示。</p>
<p><b>驗證</b>：join 原本 56.36 秒超時，修後 2 passed（含五秒斷言及不可達時未下載）；非 Linux 提示測試原本要求 Linux 通知而失敗，修後 2 passed。兩次 check-fast 均通過。</p>
<p><b>commit</b>：6da4c677、43cb04ba</p>

## 待搬 M6-體驗.1～4（4）
<p><b>決定</b>：合入 origin/main 680cda93 後依使用者要求，先完成三種讀者的 README，再做預設互動回答、即時更新、單一返回及內頁視覺。驗收用安裝預演、提示預算、元件測試和真瀏覽器桌機手機截圖。遇到外部依賴就記錄，不偽造通過。</p>

## 待搬 M5-整理.6 安裝測試根目錄（4）
<p><b>決定</b>：伺服器安裝測試同樣將 Linux 測試環境辨識成 Mac。兩套測試共用 --root 內的 Linux os-release，真主機仍用 uname。</p>

## 待搬 M5-整理.7 原生輸入與瀏覽器替代（4）
<p><b>決定</b>：依現有 native_paste 與 input_method_by 在 Linux 測剪貼簿與 IBus，Mac 測直接輸入和剪貼簿不動。檢查備用瀏覽器同樣使用原生應用程式名稱。</p>

## 待搬 M6-體驗.13 原生圖表和來源（4）
<p><b>決定</b>：依原生 data_ref、source_refs 與 widget 的 labels/values，以既有圖表顯示數值。缺資料用摘要或 fallback_text，不捏造數值。驗收看元件測試與真伺服器截圖。</p>

### 待搬 M5-整理.6 修正：安裝器依指定根目錄辨識 Linux，讓兩組安裝測試共用平台判斷
<p><b>改了</b>：crates/app/tests/install_sh.rs、crates/server/src/needs_here_tests.rs、install.sh</p>
<p><b>決定</b>：安裝器依指定根目錄的 os-release 辨識測試平台。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原本 pacman 缺兩個套件，修後 needs 和 install 各 7 項通過。</p>
<p><b>commit</b>：a0d6d72c</p>

### 待搬 M5-整理.7 修正：Mac 備用瀏覽器也使用應用程式名稱，驗證各平台的輸入路徑
<p><b>改了</b>：crates/screen/src/native_act.rs、crates/screen/tests/screen/native_find.rs、crates/screen/tests/screen/native_more.rs</p>
<p><b>決定</b>：依平台區分原生輸入與剪貼簿，備用瀏覽器也解析 Mac 應用程式名稱並去重。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原先 6 項失敗，修後 screen 17 項和本機 2 項通過。</p>
<p><b>commit</b>：f759f385</p>

### 待搬 M6-體驗.1：按使用者、安裝助手與工程師整理入門和執行流程
<p><b>改了</b>：README.md</p>
<p><b>決定</b>：分開一般使用者、安裝 Agent 和工程師的閱讀入口。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：sh install.sh --print 與 sh install.sh app --dry-run 通過，已核對文件連結。</p>
<p><b>commit</b>：02b82194</p>

### 待搬 M6-體驗.2：預設在回答直接提供可操作的比較、清單、試算與選項
<p><b>改了</b>：crates/agent/src/prompt.rs、crates/agent/src/prompt/tests.rs</p>
<p><b>決定</b>：適合比較、待辦、選擇和試算時主動輸出元件，純文字要求優先。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：提示測試先失敗，更新後 46 項通過，固定提示詞預算通過。</p>
<p><b>commit</b>：1d0383d9</p>

### 待搬 M6-體驗.3 修正：在開啟的對話即時更新互動卡片並隔離舊請求
<p><b>改了</b>：web/src/features/chat/ThreadSurfaces.test.tsx、web/src/features/chat/ThreadSurfaces.tsx</p>
<p><b>決定</b>：訂閱目前討論串的卡片事件並忽略過期回應。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原本找不到 Live，修改後 6 項通過。</p>
<p><b>commit</b>：82a7ffde</p>

### 待搬 M6-體驗.4 修正：清單可勾選、分頁可切換，移除表頭巢狀按鈕並統一互動卡片樣式
<p><b>改了</b>：web/src/ui/UiSurfaceView.css、web/src/ui/UiSurfaceView.test.tsx、web/src/ui/UiSurfaceView.tsx、web/src/ui/markdown/widget/kit/css.ts</p>
<p><b>決定</b>：提供直接勾選和切換分頁，移除表頭巢狀按鈕。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原本找不到 checkbox 且按鈕巢狀，修後 6 項和元件組 23 項通過。</p>
<p><b>commit</b>：02ab9ea9</p>

### 待搬 M6-體驗.5 修正：展開互動頁只留一個返回入口，直達原討論串或清單
<p><b>改了</b>：web/src/App.tsx、web/src/features/manage/ManageShell.tsx、web/src/features/pages/PageDrawer.test.tsx、web/src/features/pages/PageDrawer.tsx、web/src/features/pages/PagesPage.test.tsx、web/src/features/pages/PagesPage.tsx、web/src/features/shell/ChatShell.test.tsx、web/src/features/shell/ChatShell.tsx、web/src/features/shell/Shell.tsx、web/src/lib/router.test.ts、web/src/lib/router.ts</p>
<p><b>決定</b>：只留一個返回，依實際入口回到原討論串或清單。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：導覽先有 3 項失敗，修後 26 項通過。</p>
<p><b>commit</b>：2ffe2d80</p>

### 待搬 M6-體驗.6 修正：返回記憶、技能和 Bot 清單保留搜尋與篩選
<p><b>改了</b>：web/src/features/manage/bots/BotsPage.tsx、web/src/features/manage/skills/SkillsRoute.tsx、web/src/features/memory/MemoryPage.test.tsx、web/src/features/memory/MemoryRoute.tsx</p>
<p><b>決定</b>：保留記憶、技能、Bot 清單搜尋和篩選。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：返回後共用篩選原本遺失，修後 137 項通過。</p>
<p><b>commit</b>：036aef11</p>

### 待搬 M6-體驗.7 修正：普通 Markdown 待辦也能直接勾選，縮減卡片巢狀邊框與手機捲動
<p><b>改了</b>：web/src/ui/UiSurfaceView.css、web/src/ui/markdown/Markdown.test.tsx、web/src/ui/markdown/Markdown.tsx、web/src/ui/markdown/diagram/diagram.css、web/src/ui/markdown/markdown.css、web/src/ui/markdown/widget/kit/css.ts</p>
<p><b>決定</b>：Markdown 待辦在本機直接勾選，縮減手機卡片邊框。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：勾選測試先失敗，修後 29 項通過。</p>
<p><b>commit</b>：5d3d3498</p>

### 待搬 M6-體驗.8 修正：新訊息保留卡片操作，連續選擇各自記錄且失敗可重試
<p><b>改了</b>：web/src/features/chat/ChatView.tsx、web/src/features/chat/ChatViewRich.test.tsx、web/src/features/chat/ThreadSurfaces.test.tsx、web/src/features/chat/ThreadSurfaces.tsx</p>
<p><b>決定</b>：每次操作有自己的識別碼，失敗可重試。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：操作狀態測試先有 2 項失敗，修後 16 項通過。</p>
<p><b>commit</b>：bf8f8569</p>

### 待搬 M6-體驗.9 修正：互動卡片渲染前驗證節點與資料上限，支援巢狀表格資料
<p><b>改了</b>：web/src/lib/uiSurface.test.ts、web/src/lib/uiSurface.ts、web/src/ui/UiSurfaceView.tsx</p>
<p><b>決定</b>：驗證卡片節點和展開上限，解析巢狀資料。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：fast-check 找到 [1,0] 自循環，修後 11 項通過。</p>
<p><b>commit</b>：57a5fb18</p>

### 待搬 M6-體驗.10 修正：切換 Bot 不再顯示前一個 Bot 的頁面，避免舊請求覆蓋選擇
<p><b>改了</b>：web/src/App.tsx、web/src/features/pages/PageDrawer.test.tsx、web/src/features/pages/PageDrawer.tsx、web/src/lib/pageDrawerStore.ts</p>
<p><b>決定</b>：依 Bot 隔離抽屜，避免舊請求覆寫。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原先殘留前一個 Bot 的 iframe，修後 3 項通過。</p>
<p><b>commit</b>：df191ebd</p>

### 待搬 M6-體驗.11 修正：試算支援對話利率欄位與極小利率，顯示本地化標籤
<p><b>改了</b>：web/e2e/ui-surface.spec.ts、web/src/i18n/en/ui.ts、web/src/i18n/zh/ui.ts、web/src/lib/uiSurface.test.ts、web/src/lib/uiSurface.ts、web/src/ui/UiSurfaceView.test.tsx、web/src/ui/UiSurfaceView.tsx</p>
<p><b>決定</b>：支援 annual_rate_pct 和趨近零的利率，欄位標籤依語言顯示。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原本反例 [1,1,0] 且端對端顯示短線，修後 10 項通過，零利率顯示 20357.14。</p>
<p><b>commit</b>：73410adf</p>

### 待搬 M6-體驗.12 修正：選項重整後保留已選狀態，顯示卡片時收起空白提示
<p><b>改了</b>：web/e2e/ui-surface.spec.ts、web/src/features/chat/ThreadSurfaces.tsx、web/src/ui/UiSurfaceView.css、web/src/ui/UiSurfaceView.tsx</p>
<p><b>決定</b>：用伺服器記錄還原選取狀態，有卡片時收起空白提示。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原先重整後缺 aria-pressed，修後端對端通過，截圖 ui-surface-phone.png 和 ui-surface.png。</p>
<p><b>commit</b>：a607bf41</p>

### 待搬 M6-體驗.13 修正：圖表直接顯示資料，來源列出實際標籤，缺資料保留摘要
<p><b>改了</b>：web/e2e/ui-surface.spec.ts、web/src/lib/uiSurface.ts、web/src/ui/UiSurfaceView.css、web/src/ui/UiSurfaceView.test.tsx、web/src/ui/UiSurfaceView.tsx</p>
<p><b>決定</b>：用現有圖表呈現真實數值與來源標籤。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原先找不到 Invoice 42，修後 11 項通過，真伺服器即時新增圖表通過，截圖 ui-surface-chart.png。</p>
<p><b>commit</b>：16ae6292</p>

### 待搬 M6-體驗.14：回覆下方一鍵存記憶筆記，工具列不遮住卡片
<p><b>改了</b>：web/e2e/messages.spec.ts、web/src/features/chat/ReplyActions.test.tsx、web/src/features/chat/ReplyActions.tsx、web/src/features/chat/messageOps.tsx、web/src/features/chat/messages.css</p>
<p><b>決定</b>：書籤移至回覆下方，保留長按選單的其他操作。</p>
<p><b>舊版對照</b>：本機無舊版路徑，依現行程式及使用者要求。</p>
<p><b>驗證</b>：原本無法直接找到存成記憶筆記按鈕，修後聊天和提示 312 項通過。Brave 實測工具列位於卡片下方，390 和 960 寬均無橫向溢出，截圖 toolbar-390.png 和 toolbar-960.png。</p>
<p><b>commit</b>：f51de81a</p>

### 待搬 M6-體驗 批次驗收（1，卡住）
<p><b>驗證</b>：前端 345 檔 1882 項通過。使用系統 Brave 和暫時設定跑 ui-surface.spec.ts，真伺服器 1 項通過。截圖在 target/screens/。各提交 check-fast 通過。README 同步一鍵書籤位置。</p>
<p><b>卡住</b>：Leantime 缺 API 金鑰。make check-all 在安裝測試中斷，已分批重測修復項目。缺 husky 設定、真資料複本來源、flock 與預設瀏覽器，尚未完成真模型、真桌面、全套端對端（含 messages.spec.ts）、真資料試用和覆蓋率驗收。Brave 元件預覽只驗排版及操作，未驗模型產出。</p>
## 待搬 M6-安裝.1 原生安裝包（待跨平台驗收）
Leantime 可連線但本機缺 API 金鑰。驗收 macOS pkg 展開核對 App、主機、登入項目與 CLI，Linux deb 與 Windows 安裝腳本分平台驗證。決定沿用現有桌面程式，不改使用者目前安裝。兩種修法失敗先查共同假設，卡住 15 分鐘記錄原因。
<p><b>改了</b>：Makefile、README.md、scripts/native/</p>
<p><b>決定</b>：打包和安裝分開。沿用桌面首次選擇及本機工具權限。Debian 桌面、伺服器套件互斥，Windows 用 Inno Setup 6 打包，免讓使用者自行編譯。</p>
<p><b>舊版對照</b>：本機無舊版，參考 install.sh、install.ps1 和 desktop/src/local.rs。</p>
<p><b>驗證</b>：make package-mac 產生 44 MB AnyBot-arm64.pkg。展開後 cmp 兩個執行檔、codesign --verify --deep --strict、plutil、sh scripts/native/test.sh 和 commit 靜態檢查通過。</p>
<p><b>commit</b>：72f26810</p>
<p><b>卡住</b>：尚未實際覆蓋本機安裝或驗證登入，缺 Linux 與 Windows 原生測試環境。尚未做發行簽章、公證、套件庫及遠端手腳常駐。</p>

## 待搬 M6-安裝.2～5（待跨平台與正式發行驗收）
<p>Leantime 缺本機金鑰。完成條件：安裝版的 join 和主機資料分離、登入或開機復原、簽章更新走原生安裝包，補 RPM 與發行入口，跑相關測試、重新建置 pkg。排除 APT 套件庫。決定沿用既有配對與更新驗證。卡住兩次驗共同假設，15 分鐘記錄阻礙。</p>
<p><b>改了</b>：app、server 的配對，desktop 啟動與 scripts/native 三平台入口。</p>
<p><b>決定</b>：安裝版交作業系統啟動手腳，獨立資料夾避免主機鎖定，配對碼只用一次。</p>
<p><b>舊版對照</b>：沿用 hand.rs 配對與 Saved。舊版不在本機。</p>
<p><b>驗證</b>：cargo test -p anybot-app --test join native_service 真實主機收到兩次上線。server hand:: 3 項、desktop local:: 4 項及安裝腳本檢查通過。</p>
<p><b>commit</b>：8297b120</p>

### 待搬 M6-安裝.3
<p><b>改了</b>：server/update、api/update、hand、update/fetch、網頁 UpdateCard、API 型別、兩語系與測試。</p>
<p><b>決定</b>：排程預抓整包，明確確認後再備份、開啟安裝程式，Linux 交管理員。原生手腳隨套件更新，避免覆寫簽章內的執行檔。</p>
<p><b>舊版對照</b>：沿用 FR-set-26 的簽章及備份，舊版不在本機。</p>
<p><b>驗證</b>：server update:: 14 項、update fetch:: 5 項、UpdateCard 6 項通過。首次 e2e 與打包重建 dist 撞期，分開後 update.spec.ts 2 passed。Mac 以 Python fcntl.flock 鎖住原有描述符。截圖 target/screens/update-card-1440.png、update-card-390.png、target/native/real-update-card.png。</p>
<p><b>commit</b>：203a0d7d</p>

### 待搬 M6-安裝.4
<p><b>改了</b>：scripts/try-real.sh、scripts/native/try-real-test.sh。</p>
<p><b>決定</b>：在 Mac 用 ps 比對複本路徑才停 PID。</p>
<p><b>舊版對照</b>：原腳本只支援 Linux /proc。</p>
<p><b>驗證</b>：修前複本能登入但 stop 報 /proc 不存在。修後以 Mac 真資料複本啟動和停止成功。再從 pkg 解出主機，版本 0.1.0，Chrome 顯示更新卡，API 回 macos-pkg，測完停止。</p>
<p><b>commit</b>：f7caf180</p>

### 待搬 M6-安裝.5
<p><b>改了</b>：Makefile、README、scripts/native、update/sign_tool。</p>
<p><b>決定</b>：RPM 與 DEB 共用啟動設定，Windows 建置檢查 WebView2 來源簽章，發行清單須用對應內建公鑰的私鑰，不上傳。不建 APT 套件庫。</p>
<p><b>舊版對照</b>：沿用 sign-release，舊版不在本機。</p>
<p><b>驗證</b>：sign_tool 1 passed，非正式金鑰被拒絕。release_test.py 用真實 pkg 核對複製與重複拒絕，sh scripts/native/test.sh 通過。各次 commit 靜態檢查通過。</p>
<p><b>commit</b>：9a59a99a</p>
<p><b>卡住</b>：本機沒有 Linux / Windows 建置和登入環境，尚未實機安裝與重開機。缺 Apple、Windows 簽章身分、正式發行私鑰及更新來源。已驗 Mac 本機包，未覆蓋現有安裝、未送公證或上傳。</p>

## 待搬 M6-聊天排版.1（給你驗收）
<p>Leantime 本機缺金鑰。使用者截圖顯示長回答擠成一段。驗收長回答分段且文字、程式碼不變，桌機及手機驗證 see-how.spec.ts。</p>
<p><b>改了</b>：Reply、chat.css、Markdown、remarkReading、Reply.reading.test.tsx、see-how.spec.ts。</p>
<p><b>決定</b>：只分聊天回答的頂層段落，原換行保留，過長時在句末加段距。避免改到原文、複製、程式碼、清單及其他頁面。沒有推測哪些句子可以隱藏。</p>
<p><b>舊版對照</b>：本機無舊版，以使用者截圖與現有看過程行為為準。</p>
<p><b>驗證</b>：改前兩項皆失敗，長文只有 1 段。改後含 fast-check 共 14 項通過，see-how.spec.ts 4 項通過，target/screens/reply-reading-1440.png 與 reply-reading-390.png 各 3 段正文及分行條件。真資料複本 Chrome 顯示 4 段、overflow false，已停止。check-fast 通過。</p>
<p><b>commit</b>：c73ecf51</p>

## 待搬 M6-聊天元件.1～3（進行中）
<p>本機缺 Leantime 金鑰。驗收表單、滑桿、鍵盤、匯出及新增控制項，Vitest、widget.spec.ts、提示詞預算、Mac 安裝包。沿用隔離 iframe 與既有訊息介面，不開放網路。兩種修法失敗先查共同假設，卡住 15 分鐘記錄。</p>
