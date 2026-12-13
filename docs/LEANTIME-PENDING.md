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
