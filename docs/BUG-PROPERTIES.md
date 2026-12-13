# 修過的 bug 與對應的屬性測試（#689）

使用者 12-10：「把過去修過的所有 Bug 轉化成屬性測試」。這份是清單：`git log main` 裡訊息帶「修正」的 commit 共 233 個，逐個分類，logic 類寫成屬性測試。

## 方法

- 分類：**logic**＝純函式、解析、格式、規則、狀態、排序、編碼、上限、時間算法、路徑，錯的是「某一類輸入」，可以寫屬性；**ui**＝版面、CSS、文字；**env/flaky**＝時序、環境、建置、測試本身不穩；**doc**＝只改文件。
- 屬性測試寫在被測檔案旁邊的 `bug_props_tests.rs`（網頁是 `*.bug.test.ts`）；每個測試上面註解 `// bug: <hash>`，一個測試涵蓋幾個 bug 就寫幾行。Rust 用 `proptest`、網頁用 `fast-check`，產生器描述的是那個 bug 的**輸入類別**，不是那一個例子。
- 證明：每個屬性都要在修之前的程式上失敗、修之後通過。做法是把那次修正的原始碼部分暫時還原（`git apply -R`；程式搬動太多就在被測函式上暫時改回舊行為），跑那一個測試記下結果，再還原。「修前失敗？」欄寫怎麼還原的；還原不了寫原因。
- 沒寫屬性的 logic：寫原因（多半是要整個 agent／server 的非同步流程、要真的桌面或行程，這些已有例子測試或整合測試）。
- proptest 找到的反例在各 crate 的 `proptest-regressions/`，一起 commit。

## 數字（233 個修正 commit）

- logic 66（寫了屬性 45，修前確實失敗 45）、feature 3（使用者決定的功能，名字叫「修正」不是修錯）、perf 5（效能）、ui 37、env/flaky 116、doc 6。
- 第二輪（#689 補）：逐個打開 diff 重分類（env/flaky 裡有改到非測試原始碼的 40 個逐個看過），再用整輪對話、假螢幕、遷移、React hook 的測試場景補屬性；剩下沒寫的只有「要真桌面／X／金鑰圈／Chromium 行程」「純時序」「程式碼已被移除」四種（還有「資料庫歷史」：已出貨的遷移順序沒有輸入類別）。
- 第一個 commit `0bb7f82d` 的訊息寫「17 個」，其實涵蓋 13 個 bug（commit 不能改，這裡更正）。
- 屬性測試意外找到的新 bug：2 個。`e72c83da`：診斷、背景工作表、記憶地圖、舊資料匯入的日期時間用瀏覽器語言不是介面語言（`c77a88f9` 同一類，`web/src/lib/dateLocale.bug.test.ts` 掃描找到 4 處）。`376c4a2f`：`#/live/…` 帶壞掉的 `%` 跳脫時 `parseRoute` 丟 `URIError`（整頁會壞），已修，測試是 `web/src/lib/router.bug.test.ts`。
- 屬性在修前也會過的（只當防護）：`a822d492` 的「允許規則不能跳過核准卡」那一條。

## 清單

| commit | 壞了什麼 | 類別 | 測試 | 修前失敗？ |
|---|---|---|---|---|
| `58ecf6a8` | Bot 做事途中說的短句不再先當成回答顯示、再跳進「看過程」 | logic | web/src/features/chat/turnParts.bug.test.ts | 是：throwaway: held() 改成不做事（修前的行為），held 屬性失敗。2026-12-12 改寫：「不丟字」改成字的多重集合比較（不要求順序），「短句不當回答」改成 live 等於短尾巴、回答不以它結尾；設計是 PR #6 的，見 PR 說明 |
| `cad8e2a6` | 「改了沒確認」規則不再讓回答整段憋到最後才出現 | logic | crates/core/src/rules/verify/bug_props_tests.rs | 是：reverse-apply verify.rs |
| `9c249666` | 多個視窗時讀到背景視窗 | logic | crates/screen/src/native/bug_props_tests.rs | 是：reverse-apply |
| `f3517ad4` | 標題像 AnyBot 工具但帶指令或路徑的呼叫照樣要過權限閘 | logic | crates/provider/src/acp/permission/bug_props_tests.rs | 是：reverse-apply |
| `b1a5c589` | 重啟後網頁一連上就先把中斷的那輪關掉，害自動接著做找不到事做 | logic | crates/agent/src/control/auto_resume.rs (tests) | 是：throwaway: open ignores the hold flag |
| `3e24df1f` | 有「管理 AnyBot」的 Bot 改成只有安全清單內的請求不用問、連線 socket 檢查來源、小… | logic | crates/gate/src/bug_props_tests.rs | 是：throwaway: unknown routes default to harmless = the old blocklist); the other parts of this mixed commit (socket origin, indexes, UI) are env/ui |
| `8bdc5853` | Bot 自己的桌面開 GTK 程式不再卡 27 秒 | logic | crates/screen/src/native/bug_props_tests.rs | 是：throwaway: unplaced() always false |
| `7c875318` | 互動內容只有在你剛點過它時才能代你送出訊息，而且一點五秒最多一則 | logic | web/src/ui/markdown/widget/Widget.bug.test.tsx | 是：throwaway: gap check removed; the iframe-side userActivation part needs a real browser, only its text is checked by the existing test |
| `871d3a21` | 螢幕操作也能填密碼箱（type 加 secret 編號：讀瀏覽器網址列核對登入的網站，對得上才放行，… | logic | crates/screen/tests/screen/fill.rs | 是：throwaway: placeholder check removed |
| `116e179f` | Bot 做事時按 Enter／送出就是立刻插話 | logic | web/src/features/chat/keys.bug.test.ts | 是：throwaway: sendMode always queue |
| `a822d492` | 允許的規則也不能讓 Bot 跳過放寬權限的核准卡 | logic | crates/gate/src/bug_props_tests.rs | 是：for threads path (throwaway edit); the allow-rule property also passes before the fix (guard only |
| `eab2d6ce` | Bot 做到一半不再自己停下來 | logic | crates/agent/src/turn/go_on_bug_props_tests.rs | 是：throwaway: unfinished() always None = the old loop |
| `7427469f` | Bot 在等你回答問題卡時，你打的訊息直接當成回答讓它接著做 | logic | crates/agent/src/turn/bug_flows_tests.rs | 是：reverse-apply interject.rs |
| `3d2b331e` | Mac打中文時，確認選字的 Enter 不再被當成送出 | logic | web/src/lib/ime.bug.test.ts | 是：throwaway: isComposing only |
| `bb0a837f` | 記憶一有寫入就叫醒意思搜尋並在新段落有向量前不說「就緒」 | logic | crates/store/src/memory/bug_props_tests.rs | 是：throwaway: memory_bump no-op |
| `263751b8` | 還原備份時保留這台電腦的連線設定，別台的備份也不會改掉網址 | logic | crates/store/src/backup/restore/bug_props_tests.rs | 是：throwaway: skip keep_connection_settings |
| `3047037a` | 刪技能時連它的「信任腳本」和 allowed-tools 允許規則一起刪，救回來要再信任一次 | logic | crates/store/src/gate/bug_props_tests.rs | 是：throwaway: no DELETE |
| `f37ccf58` | xAI 回「不支援 reasoningEffort」也拿掉思考參數重問 | logic | crates/provider/src/http/bug_props_tests.rs | 是：throwaway edit: reverse-apply did not apply |
| `2106c3b9` | Bot 預覽行跳過回答開頭的空行 | logic | crates/store/src/threads/bug_props_tests.rs | 是：reverse-apply |
| `b343959e` | 看不到圖的模型不再收到「圖片省略」的使用者訊息 | logic | crates/agent/src/prompt/bug_props_tests.rs | 是：throwaway edit |
| `8583c144` | 沒看過畫面就用編號不動手 | logic | crates/screen/tests/screen/fill.rs | 是：throwaway: NO_LOOK_YET guard off |
| `266ea24d` | 只有訊息說模型不收圖的 400 才標「看不到圖」 | logic | crates/agent/src/prompt/bug_props_tests.rs | 是：reverse-apply |
| `98896419` | cua 不給瀏覽器／GTK 欄位的文字，空值不當作沒打進去 | logic | crates/screen/src/typed/bug_props_tests.rs | 是：reverse-apply typed.rs |
| `5e572d43` | 抽屜跟著 Bot 換，使用者按了切換這一輪就不再自動切、回合結束恢復 | logic | web/src/lib/liveStore.bug.test.ts | 是：throwaway: followBot no-op |
| `a7c283f9` | 「Bot 最近用哪個工具」照字面做 | logic | crates/store/src/threads/bug_props_tests.rs | 是：throwaway: oldest call instead of newest |
| `f1d71610` | 手腳先把所有 progress 送完才送 Done | logic | crates/machine/src/progress/bug_props_tests.rs | 是：throwaway: flush no-op |
| `0019380c` | 手腳送出前讀字改轉回主機的檢查 | logic | crates/machine/tests/machine/bug_props.rs | 是：throwaway: the hand never asks the host's check |
| `4232fca4` | 膠囊後的分頁標題和 e2e 的選擇器 | logic | web/src/lib/tabAlert.bug.test.ts | 是：throwaway: setBaseTitle no-op |
| `245d6b75` | #/memory/bot/<id> 不能用聊天路由的 bot 欄位 | logic | web/src/lib/router.bug.test.ts | 是：throwaway: bot instead of memoryBot |
| `19a52d96` | 內建技能包補預設沒裝的 3 個、錯誤原因翻譯、待安裝定期清除 | logic | crates/skills/src/pack/bug_props_tests.rs | 是：reverse-apply pack.rs + catalog |
| `5dab13ed` | 文章網址去掉追蹤參數 | logic | crates/browser/src/bug_props_tests.rs | 是：reverse-apply: 2 fail |
| `728e89cd` | 既有 Bot 補上瀏覽器點擊、輸入的預設允許規則 | logic | crates/store/src/gate/bug_props_tests.rs | 是：throwaway: both migration SQL emptied |
| `9cbdc20f` | 選單剛打開的 150 毫秒內不理會捲動 | logic | web/src/ui/usePopover.bug.test.tsx | 是：throwaway: settle guard removed |
| `413eebba` | 舊的資料庫也把 work_notes、ask_user、activity_search 補進「無害」… | logic | crates/store/src/gate/bug_props_tests.rs | 是：same |
| `6da1de3e` | 左欄等選單只在包住按鈕的那層捲動時才關，聊天自動捲到底不會關掉剛打開的選單 | logic | web/src/ui/usePopover.bug.test.tsx | 是：throwaway: any scroll closes |
| `c77a88f9` | 修改紀錄和規則的時間照介面語言顯示 | logic | web/src/lib/dateLocale.bug.test.ts | 是：scan failed on 4 default-locale date sites in the current code; ChangeHistory would fail before the fix) — NEW bugs fixed e72c83da |
| `7c7f30b2` | Bot 名稱上限改回 60 字，測試改用 NAME_MAX | logic | crates/core/src/bots/bug_props_tests.rs | 是：reverse-apply |
| `9935282e` | ⌘K 對話結果只顯示對應目前輸入的那次搜尋 | logic | web/src/features/palette/usePaletteData.bug.test.tsx | 是：throwaway: untagged results |
| `3f91b551` | 載入中按送出會等好了再送 | logic | web/src/features/chat/useChat.bug.test.tsx | 是：throwaway: early messages dropped |
| `ece8a7ed` | 載入中打的字跟著這段對話、Ctrl+數字的 e2e 不依賴其他規格的 Bot | logic | web/src/features/chat/useDraft.bug.test.tsx | 是：throwaway: not carried |
| `68aae19d` | 複製在 http 區網網址也能用、提示詞告訴模型畫圖一律用 mermaid，e2e 加心智圖 | logic | web/src/lib/clipboard.bug.test.ts | 是：throwaway: no textarea fallback |
| `80667cf6` | 群組聊天標出【使用者】、提示詞說清楚要回答使用者，只有最後一行用 @名字 開頭才算交棒 | logic | crates/agent/src/group/bug_props_tests.rs | 是：handoff_line=text: 2 fail |
| `a564a8dc` | 外接 Agent 的模型清單也從 configOptions 讀，換模型改用 session/set… | logic | crates/provider/src/acp/offer/bug_props_tests.rs | 是：throwaway: configOptions ignored = old reader |
| `d7f1597c` | 新的 Claude 模型改用 adaptive thinking 加 effort，錯誤訊息帶上服務… | logic | crates/provider/src/anthropic/bug_props_tests.rs | 是：throwaway: legacy path always |
| `a585f6df` | 外接 Agent 的工作資料夾一律用絕對路徑 | logic | crates/provider/src/acp/bug_props_tests.rs | 是：throwaway: absolute() removed |
| `415da6b1` | 自己的桌面評測不再拿使用者前面的視窗擋打字 | logic | （未寫屬性） | 無：真桌面評測工具 |
| `04460096` | 刪掉超過 30 天的技能真的會被清掉：store 原本有清理的程式，但每小時的整理沒叫它 | logic | （未寫屬性） | 無：30 天的真時鐘（純時序）；「有沒有叫到清理」是接線，不是輸入類別；已有整合測試 |
| `1ee608dd` | 螢幕操作讀得到 VNC 桌面上的按鈕和欄位：底層程式改讀那個桌面自己的無障礙匯流排和工作階段匯流排（… | logic | （未寫屬性） | 無：要真的 VNC 桌面（real_ 測試） |
| `520e6077` | 背景服務從 GNOME 帶到 Wayland 的變數時，螢幕操作不再一直「沒準備好」：GNOME 的… | logic | （未寫屬性） | 無：要真的 GNOME／X 桌面環境 |
| `43d6919e` | 背景跑時從所有能操控的 X 桌面挑最近有人動過滑鼠鍵盤的那個 | logic | （未寫屬性） | 無：要真的 X 桌面 |
| `7008b44e` | 系統金鑰圈沒解鎖時主機不再卡死在啟動：金鑰圈最多等 10 秒，沒回應就當作沒有金鑰圈，新的主金鑰改存… | logic | （未寫屬性） | 無：金鑰圈逾時是環境行為（真的金鑰圈），不能在測試裡產生 |
| `dc9604cc` | AnyBot 在背景跑時自己找得到能操控的 X11 桌面，跳過 GNOME／KDE 的 Xwayla… | logic | （未寫屬性） | 無：要真的 X 桌面 |
| `bc573343` | 在遠端 X11 桌面裡螢幕操作不再誤報「不支援」，並把自己連得上的 X11 金鑰另存給 cua-dr… | logic | （未寫屬性） | 無：要真的 xrdp 桌面 |
| `1ca2188a` | 元件樹讀到一半時間用完就多給時間再讀一次，不把沒讀到的元件當成不見了 | logic | （未寫屬性） | 無（程式碼已被後來的重構移除（cut_by_time 已不存在），沒有東西可測） |
| `611c1838` | e2e 展開檢查的按鈕用 exact 並補搜尋清單和通知對話框 | logic | （未寫屬性） | 無：模型已在快取時的競態 |
| `3d19ad47` | 評測商店的人登入時 Enter 偶爾沒送到網頁，人看到沒反應就點「 | logic | （未寫屬性） | 無：真桌面輸入法時序 |
| `ffa1393f` | 評測讀剪貼簿指向桌面的 Wayland | logic | （未寫屬性） | 無：真桌面剪貼簿（Wayland） |
| `33a233ab` | 沒登入的外接 Agent 約 10 秒內就說請自己登入 | logic | （未寫屬性） | 無：外接 Agent 登入逾時是時間行為（真的 CLI） |
| `7b48c36b` | 評測絕不對使用者原本開著的視窗按鍵或點擊 | logic | （未寫屬性） | 無：真桌面評測工具 |
| `37bff221` | 彈窗在第一個請求前就帶著開它的那一輪 | logic | （未寫屬性） | 無：要真的 Chromium 行程（彈窗的競態）；已有整合測試 |
| `4645dd46` | 手腳和主機結束時，Bot 開的瀏覽器一起關掉 | logic | （未寫屬性） | 無：要真的 Chromium 行程（結束時關瀏覽器）；已有整合測試 |
| `73154d68` | 整個連線共用一支虛擬鍵盤 | logic | （未寫屬性） | 無：虛擬鍵盤配置，要真的 X 連線 |
| `a0bfec57` | 補一步遷移 0057 把跳過的 machines 表補回來 | logic | （未寫屬性） | 無：同上（補遷移 0057）：資料庫歷史不是輸入；已有例子測試 |
| `03026ffc` | 遷移清單照合進 main 的先後排，已跑到 0050 的資料庫不會跳過 0047 | logic | （未寫屬性） | 無：遷移清單的順序是「合進 main 的先後」，沒有輸入類別可產生；已有例子測試 shipped_steps_keep_their_place |
| `9609b050` | 步數上限、卡住卡先準備好接收決定再寫「已暫停」，卡片一出現就按不會被吃掉 | logic | （未寫屬性） | 無（競態：事件寫出與接收決定之間的視窗（純時序），無法穩定重現，只有例子測試） |
| `c5925672` | M1-4.7：修正「正在跑」和事件不一致的競爭 | logic | （未寫屬性） | 無（競態：取樣順序，要真的並行（純時序），只有例子測試） |
| `123f52f0` | 定時拿掉「遲到／錯過」之分：過了排定的時間沒跑就照常跑一次排程，過了好幾次也只跑一次 | feature | — | 使用者決定拿掉「遲到／錯過」，不是修錯 |
| `1fef554b` | 群組聊天可以重新產生／重試最後一位成員 | feature | — | 使用者決定的新功能（群組重新產生），不是修錯 |
| `561ed20b` | 沒設摘要模型時用 Bot 的模型取名 | feature | — | 使用者決定（沒設摘要模型時用 Bot 的模型），不是修錯 |
| `1df8c3c4` | 螢幕操作更快更穩：每一步讀視窗元件只讀一次 | perf | — | 效能（讀元件一次），不是行為錯誤 |
| `c3d9fad3` | 背景每 5 秒看一次時，向量沒變就不重算每篇的平均和名單 | perf | — | 效能（向量沒變不重算） |
| `683f8cd9` | 每輪都送的工具說明和提示詞瘦身：workflow 參數說明改英文短句、拿掉重複的 change 結構… | perf | — | 提示詞瘦身，由 prompt-budget 檢查守住 |
| `16943107` | 沒指定位置的捲動也沿用上次的元件，不等重讀 | perf | — | 效能（捲動沿用上次元件，不等重讀） |
| `acd68bb9` | 畫面靜止一陣子就降到一半的看畫面頻率 | perf | — | 效能（畫面靜止降頻） |
| `c254a9c0` | 替好幾個帳號做事的 Bot 不再把別的帳號的人設套進來 | ui | — | 提示詞文字（模型行為），不是函式輸入類別 |
| `a2c0f546` | 打開 App 不算改了東西 | ui | — | — |
| `120871ab` | 從範本新增 Bot 要先取名字才能開始聊天，範本名稱不再直接變成 Bot 的名字 | ui | — | — |
| `9b4de878` | 桌面版第一次打開先選「用這台電腦／連到別台」、自簽憑證一鍵信任 | ui | — | — |
| `9e3cf642` | 管理 › 系統照規格和設計圖排：只開外觀、通知、備份，其他收進「連線、更新、診斷」「這台電腦和資料」 | ui | — | — |
| `9eb51956` | 聊天顏色預設改成「跟著 Bot」 | ui | — | 預設值常數 |
| `d002622e` | 等你確認的橫條不再蓋住卡片設定面板 | ui | — | — |
| `671e7158` | 工作流跑的時候點正在做事的 Bot 卡，旁邊打開那一步的對話即時看 | ui | — | — |
| `f09f6f82` | 畫布拖曳縮放每格少做事：卡片和便利貼改用 left/top 定位、小地圖的卡片畫一次整組縮放、便利貼… | ui | — | — |
| `3322367f` | 電腦上頁面頂端不再多一條 54px 空白 | ui | — | 54px 空白與工具說明文字 |
| `ff085a7b` | 沒有工作流時頁首照日程，空狀態置中在內容區、帶「新建工作流」 | ui | — | — |
| `066d9424` | 輸出卡的結果記號跟著語言，i18n 覆蓋檢查不再擋 | ui | — | 翻譯字串，i18n 檢查守住 |
| `394b924f` | 定時卡的「下次」移到「什麼時候」下面一行、工作流頁的「日程｜工作流」放在右上 | ui | — | — |
| `445ee5cc` | 技能頁的搜尋也篩「最近刪除」 | ui | — | 技能頁搜尋也篩最近刪除（元件過濾） |
| `06ac75d1` | 手腳抓不到畫面或載不到 Cisco 時把原因傳回主機，頁面顯示原因 | ui | — | — |
| `bf2b1d07` | 拿掉 shell 重複的開視窗備註 | ui | — | 提示文字重複 |
| `21e01571` | 選單按鈕一直有字、不能看的原因清楚可讀、全都不能看時中間列出來源與原因並可重試螢幕 | ui | — | — |
| `5aec8542` | 「Bot 的畫面」改成狀態列上看得到的按鈕 | ui | — | — |
| `3345c7ea` | 寬抽屜桌面並排、手機滿版、標題一行 | ui | — | — |
| `7099e5dd` | 抽屜加寬、瀏覽器和螢幕可在標題列切換 | ui | — | — |
| `40a0e62a` | 左欄釘選的 Bot 選到時不墊白卡，只把名字變粗變深 | ui | — | — |
| `c240f1c7` | 聊天上方的標題平常不要灰底，滑過或打開時才有淡底，和旁邊的圖示按鈕一致 | ui | — | — |
| `fe0161a2` | 聊天上方的膠囊更緊湊，拿掉向下箭頭，只剩頭像和名字 | ui | — | — |
| `e6079996` | 輸入框打字時只換框線顏色、不加強調色外框 | ui | — | — |
| `221ba9e1` | 對話框表單一律標籤在上、欄位撐滿 | ui | — | — |
| `4655d21d` | 記憶頁照舊版分「這個 Bot 自己的／關於你」、範圍篩選改在 API | ui | — | — |
| `db3c03ee` | 跟著 8.5～8.7 換共用元件、步驟上的即時畫面入口、接手時不替使用者問閘 | ui | — | — |
| `91db39bd` | 左欄黃點「等你」真的會亮 | ui | — | 左欄黃點：功能補上，不是輸入類別 |
| `0dbc80ea` | 提示詞區塊不用 step-result 類別，不擾亂其他規格的定位 | ui | — | — |
| `8886b0c7` | M2.5-7.1：全部放行時整站紅色橫條，一鍵切回照規則 | ui | — | — |
| `2f6c1a0f` | 手機長按加「選取文字」，可以只複製一段 | ui | — | — |
| `7ed0af4e` | 加服務對話框改成 API／外接 Agent 兩個分頁、列表列照規格、修左欄搜尋框樣式 | ui | — | — |
| `78bc91fe` | 疊頭像改成前大後小、狀態列只放單一成員、左欄頭像跟著回答的成員 | ui | — | — |
| `6efb9550` | 對話選項按 Escape 或點外面會關閉 | ui | — | — |
| `113012e5` | 左欄單一捲動、Bot 列 1.5 倍、分區不顯示數量、隱藏未完成的入口、預覽用 plainText | ui | — | — |
| `bedcf535` | M1-5.6：對話串端對端測試與截圖，修正側邊欄在 Bot 很多時的版面 | ui | — | — |
| `d5eee73c` | M1-3.5：Bot 端對端測試與管理頁修正 | ui | — | — |
| `a217e7d7` | 文件連結不連到私有的 via | env/flaky | — | — |
| `cb795f12` | 匯入測試跟上 #687.1 | env/flaky | — | — |
| `9be3b83d` | 測試跟上 11911adc | env/flaky | — | — |
| `1f2d6133` | 檔案預覽改成打開才載入後，卡片測試等預覽視窗只等 1 秒，忙的時候會超時 | env/flaky | — | — |
| `b1910af5` | 目標驗收 修正：迴圈核心照職責拆回 500 行內，架構文件的大小表照原本的量法重量 | env/flaky | — | — |
| `6bd55461` | mcp 用不到 core，拿掉沒用到的依賴 | env/flaky | — | — |
| `19be3e50` | 手機上管理頁捲不動 | env/flaky | — | — |
| `3bdaedda` | M3-10.2：widget 的 e2e和深色時 iframe 底色修正 | env/flaky | — | — |
| `1778abe8` | 桌面版畫面被往上推、底下空一塊：有滑鼠時把整個框釘在視窗上，頁面捲動或觸控板回彈都推不動 | env/flaky | — | — |
| `ed67e405` | 信任 AnyBot 改成點的就好：下載描述檔、在系統設定按安裝、輸入密碼 | env/flaky | — | — |
| `c1226da2` | 信任 AnyBot 的根憑證改成一行指令：複製、貼到終端機、輸入登入密碼就好 | env/flaky | — | — |
| `b13514ce` | 「這台電腦」的「安裝」可以直接裝 LibreOffice 這類系統套件：要管理員權限時在頁面上輸入這… | env/flaky | — | — |
| `bd679d63` | 桌面 App 連 https 位址時不再一直要密碼：主機沒開 https就直接改用同一個埠的 htt… | env/flaky | — | — |
| `c0a9bf50` | 沒改東西時重新安裝從 129 秒變 4 秒 | env/flaky | — | — |
| `d8a1ea8f` | 補上一個 commit 漏掉的檔案（install.sh 合併、install.ps1、殼的 --b… | env/flaky | — | 漏 commit 的檔案 |
| `8bdd4f31` | 安裝只留一套 install.sh，缺的 Rust／Node.js／WebKit 自己補、只問一次密… | env/flaky | — | — |
| `46442e91` | release 改成不做整體 LTO、16 個 codegen 單元，Linux 安裝小改後重編從 … | env/flaky | — | — |
| `4ea43e0e` | 桌面 App 連別台主機不再一片空白：Info.plist 放行 WKWebView 的 http … | env/flaky | — | — |
| `da2d8355` | make install 從遠端桌面的終端機跑也裝得上開機自動啟動，升級時自動換掉手動開著的舊主機，… | env/flaky | — | — |
| `5dc1d3f2` | make desktop 在 Linux 缺 WebKit／GTK 開發檔時一開始就說要裝哪些套件，… | env/flaky | — | — |
| `7590b33c` | Linux 的 make install 不用 sudo 也裝得起來 | env/flaky | — | — |
| `3a672114` | Linux 建置不再需要先裝 libdbus-1-dev | env/flaky | — | 建置依賴 |
| `59b1c4db` | 測試跟上 Mac 的全選用 Cmd+A | env/flaky | — | — |
| `0aafe360` | 放 App 的資料夾可以用 MAC_APPS 換 | env/flaky | — | — |
| `4165a09d` | 事件種類檢查不把瀏覽器協定指令當事件 | env/flaky | — | 測試工具本身（事件種類掃描）的誤判 |
| `f7c2b887` | 才編的系統瀏覽器實機測試改用分開的 cfg(test)，clippy 才認得是測試 | env/flaky | — | — |
| `6a1f1b4d` | 桌面版記得的主機就是這台而它沒在跑時，自己把這台的 AnyBot 起來 | env/flaky | — | — |
| `590d43d8` | 系統瀏覽器的實機測試只在 Mac 編譯，沒有那個瀏覽器就明確失敗、不再默默略過 | env/flaky | — | — |
| `9730eda4` | Safari 實機測試遇到要使用者開遠端自動化時不再卡住，直接失敗並說原因 | env/flaky | — | — |
| `10f82fe9` | 權限那次的格式 | env/flaky | — | — |
| `6cb64906` | 缺螢幕權限時自己叫 macOS 跳出詢問視窗，機器頁的按鈕直接開到那一頁，提示寫對 App 名字 | env/flaky | — | — |
| `97c4b9ae` | 殼的頁面在矮視窗可以捲動、不切掉上半 | env/flaky | — | — |
| `492ab867` | 合併 origin/main：Mac 上 make run 的檔名修正 | env/flaky | — | — |
| `7b25c6a6` | 上 make run 建不起網頁（五個邏輯檔改名，不再跟元件只差大小寫：attachmentStat… | env/flaky | — | — |
| `a7ac2229` | 桌面版自己帶主機，這台沒有 AnyBot 在跑就自己啟動 | env/flaky | — | — |
| `4b3f49a5` | Bot 頭像跟著狀態的 e2e 改寫五百字、等久一點 | env/flaky | — | — |
| `f31c2a34` | 補今天 M6 程式的單元測試 | env/flaky | — | — |
| `9dfe9a4e` | 文件註解 | env/flaky | — | — |
| `d9c17c7e` | 「某幾種事件的最新一筆」測試改用登記過的事件種類 | env/flaky | — | 測試改用登記過的事件種類 |
| `ed75cca1` | 閒置手腳的記憶體檢查分開算程式檔頁和自己配置的 | env/flaky | — | — |
| `bcb2170e` | 事件種類檢查不把「memory.db」「model.onnx」這類檔名當成事件 | env/flaky | — | 測試工具本身（事件種類掃描）的誤判 |
| `30a57c2e` | 安裝對話框的測試照新的「打開 https 那組」網址 | env/flaky | — | — |
| `8cbb08c9` | e2e 之間保留記憶的嵌入模型，全套 e2e 不再每次下載 95MB | env/flaky | — | — |
| `5ba99e4a` | 補每則訊息用意思找到記憶的測試 | env/flaky | — | 補測試 |
| `8c05fbd1` | 通知對話框和 useNotify 搬到 ui/、lib/，通知卡也搬進系統頁 | env/flaky | — | — |
| `0a627eff` | admin e2e 的「檢查」按鈕用 exact | env/flaky | — | — |
| `6295959a` | 診斷不再重複顯示版本 | env/flaky | — | — |
| `0c893b94` | 桌面殼自己的字跟著主機的介面語言，拿掉 sys-locale | env/flaky | — | — |
| `26b15a76` | 看工作流進行中對話的 e2e 一看到進行中就點，故事寫長一點 | env/flaky | — | — |
| `b8a5a734` | 停止的測試等工具真的被丟掉，不再偶爾失敗 | env/flaky | — | — |
| `a156740a` | e2e 搜尋跳到訊息偶爾點到「對話名字相符」那一筆：改成挑摘要是那句話的那一筆 | env/flaky | — | — |
| `fb0c36cd` | 定時測試不再偶爾失敗：執行的狀態寫成「失敗」之後，連續失敗的計數和暫停才在 driver 收尾時做，… | env/flaky | — | 定時測試的競態 |
| `8923d859` | 真桌面的鎖從 worktree 跑也用主 repo 的 target/real-desktop.lo… | env/flaky | — | — |
| `03ceedc8` | 合併 pe2e3：全套 e2e 243 全過 | env/flaky | — | — |
| `5b609d95` | web 單元測試補到 95%（RuleEditor、CardFields、Board、Canvas … | env/flaky | — | — |
| `771d52fa` | e2e 在全套下穩定：@名字的顏色等它成立再判斷、技能復原後先等「最近刪除」那列消失再找清單裡的那列 | env/flaky | — | — |
| `9e2d4268` | e2e 在全套下穩定：瀏覽器打字的回報照頁面順序排、真 Bot 建工作流時用 MutationObs… | env/flaky | — | — |
| `82fc8df4` | M5-5.5：e2e flowChat.spec（husky 真模型：聊天裡建工作流跳到畫布旁邊、卡… | env/flaky | — | — |
| `4b3b0076` | M5-4.6：日程 e2e、fr-scope 拿掉已有測試的 | env/flaky | — | — |
| `e94cdd91` | 全部頁面截圖加「自動化」 | env/flaky | — | — |
| `d507208d` | 全套 e2e 再抓到的三處 | env/flaky | — | — |
| `99be8014` | check-all 的真測試篩選也跑 tests/ 最上層的 real_husky_* | env/flaky | — | — |
| `09f219b9` | 真 husky 的 e2e 不再被 30 秒上限和共用資料弄壞 | env/flaky | — | — |
| `516e084c` | 要看圖片的測試打 Grok | env/flaky | — | — |
| `11a6f5fb` | 文件連結不連私有項目 | env/flaky | — | — |
| `40c11497` | 補上 Cargo.lock | env/flaky | — | — |
| `c24923d9` | 評測看下一張的寫法不用泛型遞迴 | env/flaky | — | 編不過 |
| `54fdb9e9` | Pace 的文件不連到私有常數 | env/flaky | — | — |
| `52683bbc` | 看門狗的參數和啟動搬到 anybot-tools，files 和 browser 共用 | env/flaky | — | 搬程式碼的重構 |
| `e9648620` | mention e2e 改驗「沒有底色、強調色」 | env/flaky | — | — |
| `7e398d9f` | e2e 不再用 Esc 繞過、手機滿版、expand.spec 補寬抽屜 | env/flaky | — | — |
| `c5af83a9` | 合併 pfix：M4 第三批 check-all 修正 | env/flaky | — | — |
| `7d9c21e1` | e2e 建置不釘螢幕底層、樣張頁載入後才點、screen 補單元測試 | env/flaky | — | — |
| `4746f809` | FR-scr-17、18 已有測試，從 untested 拿掉 | env/flaky | — | — |
| `18d1844a` | durability 測試改用 SIGKILL 結束子程序，不再 abort 產生 core dum… | env/flaky | — | — |
| `348fa51a` | machine e2e 起第二個 anybot 的測試放寬到 90 秒 | env/flaky | — | — |
| `40d39270` | mention e2e 分開數回答內文和「問了 @B」的標籤 | env/flaky | — | — |
| `aef2c041` | proto 的文件不連到私有模組 | env/flaky | — | — |
| `2974ac6e` | rail-find 的 Bot 數照「新 Bot 不自動釘選」改成 9 | env/flaky | — | — |
| `c36643f7` | make release | env/flaky | — | — |
| `ccc51cba` | join 測試「連不到主機」改用埠 1，不再和另一個測試的主機撞埠 | env/flaky | — | — |
| `c4dea8b5` | e2e 加左欄預覽和 last_line 看到改好的繁體 | env/flaky | — | — |
| `13d3765a` | 提議規則的確認卡放在回答下面 | env/flaky | — | — |
| `cb8c28ca` | e2e 的加一台指令在預設埠時不帶埠號 | env/flaky | — | — |
| `5bc3eba3` | 合併 ulast：#428 8.8 收尾（拿掉全部放行紅色橫條、聊天上方改成膠囊 BotPill、問… | env/flaky | — | — |
| `78d934d7` | group e2e 等對話網址穩定再跳頁、notify-sound 的分頁標題照新格式 | env/flaky | — | — |
| `13ddb051` | threads e2e 的對話標題改看分頁標題 | env/flaky | — | — |
| `16edbf1c` | paging e2e 的對話標題改看分頁標題 | env/flaky | — | — |
| `f0bdc549` | 全套 e2e 的三處 | env/flaky | — | — |
| `ef869ad5` | browser find.rs 的文件連到私有的 NAMES，make check 的文件關卡擋下，… | env/flaky | — | — |
| `74d565a1` | 記憶 e2e 的選擇器跟著頂端切換改 | env/flaky | — | — |
| `cfd7e9e4` | secrets-fill e2e 測完刪掉自己存的秘密 | env/flaky | — | — |
| `f44025e3` | e2e 多拍 ⋯ 選單截圖 | env/flaky | — | — |
| `07f9111f` | 8.5～8.7 合進後壞掉的 8 個 e2e | env/flaky | — | — |
| `a80df959` | 記憶頁和聊天的 e2e、頁面總覽加記憶頁、標題和段落標題一樣就不重複 | env/flaky | — | — |
| `f31b98ee` | e2e 不留全部放行的 Bot、瀏覽器開關的舊斷言、手機展開先按篩選、步數上限寫明、i18n 略過展… | env/flaky | — | — |
| `c50cabda` | SKILL.md 編輯框高度、e2e 對話框名稱 | env/flaky | — | — |
| `107679c4` | e2e 跟著新元件改、輸入框自動長高、頁面頂列不再重複標題 | env/flaky | — | — |
| `a0696003` | fixes.spec 的頁首選擇器改 .pg-head h1 | env/flaky | — | — |
| `4e0af08c` | 日誌照這台電腦的時區、備援順序測試 | env/flaky | — | 日誌時區取決於這台電腦的時區；備援順序已有例子測試 |
| `ab097389` | rich.spec 滑過圖表改成重試到出現數字，忙碌時不再偶發失敗 | env/flaky | — | — |
| `a4b016ba` | 送出選單留著 send-pop 這個 class | env/flaky | — | — |
| `bccbf4e5` | 分頁同步的 e2e 改用步數上限 | env/flaky | — | — |
| `aaf1e7d9` | Cargo.lock 跟著拿掉 core 的 chrono-tz | env/flaky | — | — |
| `a885f2d9` | 合併後 core 的編譯期函式在執行時也測，gen_types 開發工具不算覆蓋率 | env/flaky | — | 測試補強：編譯期函式在執行時也測 |
| `a08550f3` | 合併 main：#283 問題卡和工作筆記、#287 外接 Agent A 級、黃點修正 | env/flaky | — | — |
| `ad28afb8` | 問題卡 e2e 改名 loop-ask.spec.ts | env/flaky | — | — |
| `d2a3a0b2` | 紅色橫條改 role=status，其他 e2e 的定位不被它擾亂 | env/flaky | — | — |
| `f6fc53c5` | e2e 的匯入範例不跟其他規格的「github」撞名、結束時清掉自己加的秘密 | env/flaky | — | — |
| `91e152a7` | B 級端對端排到最後 | env/flaky | — | — |
| `07fa880c` | B 級端對端改名排在 auth 之後、Bot 名稱不跟 ui-agent 撞 | env/flaky | — | — |
| `ce9a6d4f` | e2e 的 Bot 名字改成不會跟其他規格撞名 | env/flaky | — | — |
| `98f275fa` | e2e 檔名改成 upload.spec.ts，排在 auth 之後 | env/flaky | — | — |
| `e6e99036` | 左欄搜尋面板照左欄寬度展開、拿掉瀏覽器自帶的清除鈕、e2e 拍 search.png | env/flaky | — | — |
| `437fda0e` | M1-5.4：把過長的 API 測試拆開 | env/flaky | — | — |
| `6e40837e` | M0-4.5：修正 clippy needless_borrow | env/flaky | — | — |
| `89b9142e` | 規範：防護網寫成規則和機器檢查（#689 修 bug 一定附測試、commit-msg 擋沒附測試的… | doc | — | — |
| `36b2201b` | 紀錄：舊版 Bot 資料分析和五個修正已搬到 Leantime #670，從 LEANTIME-PE… | doc | — | — |
| `d5eae34d` | 紀錄：舊版 Bot 資料分析和五個修正寫進 docs/LEANTIME-PENDING.md 待搬 | doc | — | — |
| `7ce038cf` | 規格對照加進 22 頁，FR-mig-8 標在報告的測試上 | doc | — | — |
| `e1f37164` | 架構文件補紀錄檔 | doc | — | — |
| `51b62308` | SUPERVISOR.md：更新現在做到哪 | doc | — | — |
