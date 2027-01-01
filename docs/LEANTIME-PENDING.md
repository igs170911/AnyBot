# 待搬到 Leantime 的紀錄

Leantime 連不上時，紀錄先寫在這裡（規則在 AGENTS.md 第二節）。一件事一段，欄位跟 AGENTS.md 第八節一樣。連得上之後監督者搬成票和子任務，搬完的段落刪掉。


## 待搬：裝好就能用螢幕（12-26）

<p><b>來源</b>：使用者 12-26：「Install 十應該也要幫她安裝手腳該有的 不然螢幕用不了欸 還是說在機器那邊要讓他可以使用呢」。</p>
<p><b>改了</b>：<code>install.sh</code>（<code>screen_driver</code>）、<code>crates/app/src/main.rs</code>（<code>__anybot_screen_driver</code>）、<code>crates/server/src/screen_here.rs</code>、<code>web/src/features/manage/machines/MachineRow.tsx</code>。</p>
<p><b>決定</b>：①螢幕底層本來就會在第一次啟動時自己下載，只是沒人看得到、失敗也不知道；改成安裝時就抓好並說結果，主機和手腳都一樣。②主機比桌面早啟動時以前就放棄了，改成等桌面出現。③「機器」頁的重試從選單搬到原因旁邊（只留一處）。④不另外做安裝頁或設定。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>a_desktop_that_shows_up_later_is_waited_for</code>、<code>what_the_screen_needs_is_fetched_with_the_install_and_a_failure_does_not_end_it</code>、<code>MachinesPage.test.tsx</code>；真的從發行來源下載一次。</p>
<p><b>沒驗證</b>：真的桌面（這台沒有）、Mac；手腳比桌面早啟動時，仍要重新連上主機才會更新「有沒有螢幕」。</p>

## 待搬：背景服務找不到 Claude Code、Codex、OpenCode（12-26）

<p><b>來源</b>：使用者 12-26：安裝完抓不到 Claude Code 等；他的主機連測 5 次 OpenCode 都是 <code>agent_missing</code>，程式在 <code>~/.opencode/bin</code>。「你幫我 make install 也要確認跟安裝」。</p>
<p><b>改了</b>：<code>scripts/native/anybot-run</code>、<code>crates/app/src/run_here.rs</code>（新，<code>__anybot_run</code>）、<code>install.sh</code>、<code>desktop/src/local.rs</code>、<code>scripts/native/mac-cli</code>、<code>crates/core/src/needs.rs</code>＋<code>crates/tools/src/needs.rs</code>（新的一項 <code>node</code>）、<code>crates/provider/src/acp/startable.rs</code>（新，Windows 的 <code>.cmd</code>）、<code>web/src/ui/AgentCards.tsx</code>。</p>
<p><b>決定</b>：①不另做一套：Linux 套件已有的 <code>anybot-run</code> 編進主機程式，每種裝法都用它。②<code>~/.local/bin</code>、<code>~/.opencode/bin</code> 還不存在也先放進 PATH，之後裝的不用重開。③Node.js 要 22 以上（轉接器的要求），多數系統套件太舊，所以從 nodejs.org 下載、核對 SHA-256，放 <code>~/AnyBot/.tools/node</code>；是「這台電腦」清單的一項，「安裝」按鈕同一套。④別家的程式逐個問，預設不裝。⑤舊版主機不認得 <code>__anybot_run</code>，安裝時先試，不認得就照舊啟動。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照（<code>anybot-run</code> 本來就照舊版 <code>cloudbox::tool_path</code>）。</p>
<p><b>驗證</b>：同一個執行檔用 <code>PATH=/usr/bin:/bin</code> 啟動，<code>/api/providers/templates</code> 的 claude、opencode 修之前是 <code>installed:false</code>，修之後是 <code>true</code>；真的從 nodejs.org 裝好 v24.24.0。<code>install_sh</code>、<code>native_linux</code> 的新測試過。</p>
<p><b>沒驗證</b>：真的 Mac、Windows；真的登入後聊一輪；各家的一行安裝沒有真的跑；<code>make check-all</code>。</p>

## 待搬：介面整理第 1 批：不漏事（12-23，共五批）

<p><b>來源</b>：使用者 12-23：「用任何方法看一下我現在 UIUX 如果是你設計的話，有可能好100倍嗎？給我計劃」，計畫五批全做。</p>
<p><b>改了</b>：<code>crates/store/src/threads/state.rs</code>（新，INV-bot-1）、<code>threads/list.rs</code>、<code>tasks/list.rs</code>、<code>crates/agent</code>（<code>projection.rs</code>、<code>regenerate.rs</code>、<code>manage.rs</code>）、<code>crates/server/src/api/bots.rs</code>、<code>web</code>（新的 <code>lib/botHref.ts</code>、<code>features/shell/BotDot.tsx</code>、<code>theme/touch.css</code>、<code>theme/contrast.test.ts</code>；<code>theme.css</code>、左欄、手機首頁、快速跳轉、對話清單）、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①清單直接說「哪一段對話、為什麼」（<code>state: {need, thread_id}</code>），取代兩個是非值；順序是等你 > 沒做完 > 有新回覆 > 正在做。②沒做完只標到這台裝置看過為止。③Bot 做到一半時說的話（包含回答提問卡）帶 <code>interjected</code>，畫面和伺服器都不把它當成「沒人回」。④灰字、狀態字、程式碼的註解加深到對比 4.5 以上；品牌的強調色 <code>--acc</code> 沒動。⑤手指的大小集中一個檔，滑鼠的樣子不變。</p>
<p><b>順便修的錯</b>：手機聊天頁首看不到 Bot 名字；手機首頁的搜尋框貼到螢幕邊。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：三個錯的測試修之前失敗、修之後通過（<code>a_message_said_while_a_turn_worked_is_not_one_without_a_reply</code>、<code>what_was_said_while_the_turn_worked_is_not_one</code>、<code>contrast.test.ts</code>）；<code>e2e/neverMiss.spec.ts</code> 三條過：從檔案頁按 Bot、按選項，兩下答完；失敗有紅點，看過就消；手機五頁能按的都 ≥44px、沒有橫向捲動。灰字對比 3.23～3.70 → 5.02～5.76。</p>
<p><b>沒驗證</b>：要 husky 的 e2e（這台連不到）、真的手機、<code>make check-all</code>。</p>

## 待搬：介面整理第 2 批：「現在」首頁（12-23，共五批）

<p><b>來源</b>：同第 1 批；使用者選「有事等你就開『現在』，沒有就回到上次的 Bot」。</p>
<p><b>改了</b>：<code>crates/store/src/threads/now.rs</code>、<code>gist.rs</code>（新，INV-now-1）、<code>crates/server/src/api/now.rs</code>（新，<code>GET /api/now</code>）、<code>web/src/features/now/</code>（新）、<code>ui/PromptBox</code>（新）、<code>lib/nowStore.ts</code>、<code>lib/api/now.ts</code>（新）、<code>features/shell</code>（<code>NowEntry</code>、<code>PhoneTabs</code>、<code>useLanding</code>）、<code>lib/errorPlan.ts</code>（從 <code>features/chat</code> 搬來，兩邊都用）、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①一個 API 一次給完「等你／正在做／剛做完」，卡片的內容也在裡面，頁面不用再逐段讀對話。②提問卡、核准卡用對話裡同一個元件。③只在打開的那一刻判斷要不要跳到「現在」，之後不跳。④左欄和清單的灰字跳過開場白，取第一句有內容的。⑤取代 12-04「任務頁不放左欄入口」（使用者同意）。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/nowHome.spec.ts</code> 三條過：打開就在「現在」、兩件事各按一下做完、人沒離開那頁；沒事時開上次的 Bot；沒做完的可以重試；手機能按的都 ≥44px。store、server、網頁的單元測試過。</p>
<p><b>沒驗證</b>：要 husky 的 e2e（這台連不到）、真的手機、<code>make check-all</code>。</p>

## 待搬：介面整理第 3 批：導覽（12-23，共五批）

<p><b>來源</b>：同第 1 批。720 高、10 個 Bot 時，左欄的「檔案」「自動化」被擠到看不見；找 Bot 和找對話是兩個框；手機到不了記憶、自動化、用量。</p>
<p><b>改了</b>：<code>web/src/lib/places.ts</code>（新，每頁的名字、圖示、網址只寫這裡）、<code>lib/paletteStore.ts</code>（新）、<code>features/shell</code>（<code>Rail</code> 拆出 <code>AddMenu</code>、<code>RailEntries</code>、<code>RailFound</code>；新 <code>BotLine</code>、<code>FoundThreads</code>、<code>useFound</code>、<code>useMinute</code>、<code>MorePage</code>、<code>railCompact.css</code>）、<code>features/palette</code>、<code>features/manage/ManageShell</code>、<code>docs/UI.md</code>。刪掉 <code>features/threads/Search</code>、<code>shell/BotFilter</code>。</p>
<p><b>決定</b>：①只有 Bot 清單會捲，上下兩段入口固定。②搜尋合成一格，開著某個 Bot 時仍先找它的對話（維持 FR-thr-8）。③一列的第二行在等你／沒做完／正在做時換成狀態，不然放最後一句。④手機分頁「管理」換成「更多」，列出其他每一頁；任務頁只在那裡，不在分頁列（12-02 的規則不變）。⑤Ctrl+K 打字時找得到每一頁和訊息內容。⑥順便修好：手機清單的狀態點以前寬度是 0、看不到；Ctrl+K 的輸入框沒有撐滿。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/rail-find.spec.ts</code>（720 高、14 個 Bot 時入口全看得到；手機用點的到每一頁；一格搜尋找到 Bot 和對話）、<code>nowHome.spec.ts</code>（狀態點 8px）；網頁單元測試過。</p>
<p><b>沒驗證</b>：要 husky 的 e2e（這台連不到）、真的手機、<code>make check-all</code>。</p>

## 待搬：介面整理第 4 批：設定變短（12-23，共五批）

<p><b>來源</b>：同第 1 批。</p>
<p><b>改了</b>：<code>features/manage/bots</code>（<code>BotPage</code>、<code>AdvancedCard</code>）、<code>features/manage/security</code>（<code>SecurityPage</code>、<code>SecretsCard</code>、<code>secrets.ts</code>）、<code>features/manage/system/BackupCard.tsx</code>、<code>ui/AbilityCards</code>、<code>ui/ModelCard</code>、<code>ui/ChangeHistory</code>、<code>lib/router.ts</code>（管理的網址多一段分頁）、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①Bot 頁分常用／規則／進階，安全頁分秘密／規則／瀏覽器，分頁寫在網址裡。②「檔案與指令」「瀏覽器」以前同一張卡出現兩次（開關和等級），只留等級；「管理 AnyBot」只有開和關，留開關。聊天上的 Bot 設定抽屜不變（快速開關）。③連線憑證和推播的金鑰只在畫面上不列，API 照舊回傳，刪除一樣擋著。④安全頁的規則和「所有 Bot 的預設」的規則是同一份，兩邊都留。⑤備份的兩個按鈕搬到卡片標題右邊。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：1440×900 同一份資料改前改後的高度：Bot 2304 → 1075、安全 2077 → 一個畫面、系統 1058 → 986。網頁單元測試過。e2e 過：ability、bots、browser、design、history、pages、secrets、neverMiss、shell-pin、rail-find、nowHome、backup、finish、i18n、manage-tool、gate、gateui、expand，rules 4 條過 3 條（剩下那條要 husky，這台連不到）。</p>
<p><b>順便修</b>（UX-4.3）：左欄打開 Bot 的「⋯」時，那個 Bot 剛好開始做事、整列跳到最上面，清單自己捲動，選單就自己關掉。改成只有人自己捲才關。測試修之前 2 條失敗（反例 rail、150ms、不是手動），修之後 7 條過。</p>
<p><b>沒驗證</b>：真的手機、<code>make check-all</code>。</p>

## 待搬：介面整理第 5 批：聊天細節（12-23，共五批）

<p><b>來源</b>：同第 1 批。Bot 問你時畫面有兩個輸入框，在下面那格打字會變成插話、不是答案；核准卡寫的是工具名和一大段 JSON，要看懂才能決定；表格每張都叫「表格」；修改紀錄顯示 <code>allow_all</code>。</p>
<p><b>改了</b>：<code>features/chat</code>（<code>Composer</code>、<code>SendButtons</code>、<code>ChatView</code>、<code>useChat</code>、<code>LoopCards</code>、<code>ApprovalCard</code>、<code>Reply</code>，新 <code>AnsweredLine</code>）、新 <code>lib/gatePlain.ts</code>、<code>ui/markdown/Table.tsx</code>、<code>ui/historyText.ts</code>、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①Bot 在問時，聊天的輸入框就是答案，按鈕寫「回答」；指令和有附檔的照舊當訊息；沒送到時字放回輸入框。「現在」頁沒有聊天輸入框，卡片照舊自己帶一格。②回答過的問題和答案留在對話裡一行（以前要打開「看過程」才看得到）。③核准卡第一句用動作講，只列要同意的部分，原始呼叫收起來；網頁上的按鈕文字最多放 30 個字進句子，免得網頁用長文字冒充說明。④按鈕、儲存規則、逾時的行為都沒動。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：整組 119 條過 95 條；沒過的 24 條裡 21 條只缺 husky（這台連不到），另外 3 條是測試寫法（手機那條用了 tap；<code>notify</code>、<code>send</code> 以為手機打開一定是 Bot 清單，有事等著時其實是「現在」），改好後都過</p>
<p><b>沒驗證</b>：要 husky 的 e2e（這台連不到）、真的手機、語音回答、<code>make check-all</code>。</p>

## 待搬：登入過的裝置每台都叫「未命名的裝置」、IP 不是現在的（12-23）

<p><b>來源</b>：使用者 12-23 附「登入過的裝置」的截圖：「這個的計算好像有點問題」。他沒說是哪個值，以下是查程式找到、確定錯的。</p>
<p><b>改了</b>：<code>crates/store</code>（<code>0086_device_ip.sql</code>、<code>auth.rs</code>）、<code>crates/server/src/auth</code>（<code>session.rs</code>、<code>guard.rs</code>、<code>devices.rs</code>）、<code>DevicesCard.tsx</code>、<code>notifyCore.ts</code>。</p>
<p><b>決定</b>：①登入頁從來沒送名字，所以沒名字的用瀏覽器自己的說明顯示「系統 · 瀏覽器」，以前登入的也適用，不加「取名字」的功能。②IP 改記最後使用的位址（跟最後使用時間一起，最多 30 秒寫一次），舊的先填登入時的。③圖示分電腦和手機平板。④清單仍只列還在登入的，登出的不列。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：store auth 和 db、server auth 和 machines、網頁相關測試都過；<code>machine.spec.ts</code> 5 過；1280×800 深色錄影看過。</p>
<p><b>沒驗證</b>：iPad 的 Safari 預設自稱 Mac，會顯示成 Mac；使用者主機的真資料。</p>

## 待搬：省 token（M6-省token）

<p><b>來源</b>：使用者 12-15：「請幫我好好修正，我需要最省 token 最省錢的方式，但是現在的功能全部不能被閹割，準度也不能下降」。</p>
<p><b>量到的現況</b>（正式主機 12-07～12-15，唯讀）：API（xAI、husky）1,837 次呼叫、每次約 3 萬 token、快取命中約 75%；「收起舊結果」之後的那一步命中率約 49%（平常 85%），約 281 次、510 萬 token 沒命中。Claude Code 304 次呼叫、讀快取 2,540 萬、寫快取 173 萬；其中沒有 session 的一次性小工作（整理記憶、取標題、整理經驗、日誌）52 次，每次開一個完整的 Claude Code（起跳 2.26 萬），佔寫快取 62 萬。</p>
<p><b>怎樣算完成</b>（能檢查）：①.1 的屬性測試在修之前失敗、修之後通過；同一段模擬對話的「歷史被改寫的步數」修之前後兩個數字。②.2 的測試證明一次性請求帶精簡選項、有 session 或有工具的請求不帶；真的 Claude Code 跑一次一次性請求，session 檔的第一筆用量修之前（2.26 萬）和修之後兩個數字。③ check-fast 綠、改到的測試綠。</p>
<p><b>子任務</b>：</p>
<ul>
<li><b>.1 收起舊結果改成一批一批</b>（agent）：現在脈絡過了 start_pct 之後每一步都把收起的邊界往前移一則，等於每步改寫歷史中段、後面的快取全失效。改成：待收起的舊結果累積到約視窗 10% 才收一次；什麼時候開始寫摘要、什麼時候到硬上限，用「假設已經收起」的長度判斷，所以摘要的時機和以前完全一樣，只是中間帶著的原文比較多（資訊只多不少）。</li>
<li><b>.2 外接 Agent 的一次性請求不帶整套 Claude Code</b>（provider）：沒有 session、沒有工具、沒有 host 的請求（標題、記憶整理、日誌、摘要…本來就只要文字），開 session 時用 `_meta.systemPrompt`（一句話）和 `_meta.claudeCode.options.tools: []`、不接 MCP；設定來源不動（登入可能靠 settings 的 env）。只對 kind＝claude 送，別家不送。</li>
</ul>
<p><b>這次不做、原因</b>：</p>
<ul>
<li>閒置後接回原 session：量過之後不省。接回等於把 Claude Code 自己那份完整脈絡（含全部截圖，常常 20 萬）重新寫進快取，比現在重貼 AnyBot 整理過的歷史（7～9 萬）還貴。</li>
<li>外接 Agent 一輪內截圖一直累積（3 萬長到 28 萬）：AnyBot 改不到 Claude Code 自己的脈絡，要靠它自己的清理／壓縮設定，正在查文件，查到有文件依據的做法再開子任務。</li>
<li>`computer`／`browser` 一步做多個動作、背景小工作改用便宜模型：會改到工具行為或使用者選的模型，要使用者決定。</li>
</ul>
<p><b>決定紀錄</b>：</p>
<ul>
<li>12-15「閒置後接回原 session」不做：接回的脈絡比重貼的大，量過不省（見上）。</li>
<li>12-15 一次性請求不送 settingSources：使用者的登入可能靠 settings 的 env。實測不用再關連接器、技能、自動記憶，起跳已經剩 613。</li>
<li>12-15 .1 的批次大小定視窗 10%，不做成使用者看得到的設定（`collapse_batch_pct` 只有測試會改）。</li>
</ul>

### 待搬子任務：M6-省token.1 收起舊結果改成一批一批
<p><b>改了</b>：crates/agent/src/turn/context.rs、crates/agent/src/looping/settings.rs、crates/agent/src/turn/context_tests.rs、crates/agent/src/turn/context_tests/batch_tests.rs（新）、docs/INVARIANTS.md（INV-ctx-2）</p>
<p><b>決定</b>：每步先算「假設現在收起」的長度（事件後面加一個不寫進資料庫的 context.collapsed 重建訊息再估）。真的收只在待收量 ≥ 視窗 10% 或到 stop_pct；開始寫摘要改看假設收起後的長度，所以摘要時機和以前一樣。too_long 的救援沒動。過了 start_pct 之後每步多重建一次訊息來估算，這筆成本沒量。</p>
<p><b>舊版對照</b>：沒有參考舊版；這是新版自己的收起機制。</p>
<p><b>驗證</b>：between_batches_the_history_is_left_alone 修之前「5 collapses in 30 steps … FAILED. 0 passed; 1 failed」，修之後 context_tests「ok. 11 passed; 0 failed; 1 ignored」。屬性測試：非收起／非摘要的步驟，前一步訊息是下一步的前綴；摘要開始的步數和批次＝0（舊行為）相同。量測（假模型，40 步、每步 3,000 字結果、視窗 30,000，舊行為用批次＝0 模擬，一次）：歷史被改寫的步數 13 → 6，context.collapsed 11 → 4。結論：變省（改寫次數少一半以上）；限制：假模型、一組輸入，真的快取命中率要上線後看 model.call 的 cache_read。全套 anybot-agent 在高負載下有兩個看時間的測試失敗，單獨重跑都過。</p>
<p><b>commit</b>：37b128d4（合併 c7a7103f）</p>

### 待搬子任務：M6-省token.2 外接 Agent 的一次性請求不帶整套 Claude Code
<p><b>改了</b>：crates/provider/src/acp/lean.rs（新）、crates/provider/src/acp.rs、crates/provider/src/bin/fake_acp_agent.rs、crates/provider/tests/acp_lean.rs（新）</p>
<p><b>決定</b>：kind＝claude、沒有 session、沒有 host、沒有工具四個條件都成立，session/new 才帶 _meta（systemPrompt 一句英文、disableBuiltInTools、claudeCode.options 的 tools: []、mcpServers: {}、strictMcpConfig）。其他請求和別家 Agent 完全不變。假 Agent 多一個 metareport 回報它收到的 _meta。</p>
<p><b>舊版對照</b>：沒有參考舊版。</p>
<p><b>驗證</b>：cargo test -p anybot-provider acp「82 passed」、acp_lean「2 passed」。真的 Claude Code（claude-agent-acp 0.113.0，各跑一次「Reply with the single word OK.」，讀 session 檔第一筆用量）：改之前 寫快取 13,458＋讀快取 12,335＝25,797；改之後 寫快取 611＋讀 0＝613，兩次都回 OK。結論：變省；限制：各一次、同一台、預設模型，只量起跳的固定開銷。</p>
<p><b>commit</b>：87fbf293（合併 c19dbcb7）</p>

### 待搬子任務：M6-省token.3 Claude Code 的自動壓縮門檻設成 AnyBot 自己的視窗
<p><b>來源</b>：使用者 12-15：「好你都想辦法幫我改就對了」。</p>
<p><b>改了</b>：crates/core/src/agents.rs（CONTEXT_WINDOW＝128,000）、crates/core/src/lib.rs、crates/agent/src/looping/settings.rs、crates/provider/src/acp/env.rs（新）、crates/provider/src/acp.rs、acp/wire.rs、acp/handshake.rs、wire_tests.rs、handshake_resume_tests.rs</p>
<p><b>決定</b>：只對 kind＝claude 的子行程多設 CLAUDE_CODE_AUTO_COMPACT_WINDOW＝128000（只加，不動繼承的環境）；數字和 API 模型的收起／摘要視窗是同一個常數。Claude Code 沒有「自動丟舊工具結果」的開關，官方做法只有壓縮；預設要到 20～40 萬才壓。代價：壓縮是 Claude Code 自己寫摘要，舊截圖和舊結果的細節會不見，跟 API 模型本來就有的摘要是同一種取捨，但一輪內壓縮之後 Bot 的表現還沒有在真的電腦操作上評過。</p>
<p><b>舊版對照</b>：沒有參考舊版。</p>
<p><b>驗證</b>：cargo test -p anybot-provider acp「84 passed」（含只有 claude 帶這個變數、子行程真的收到而且 PATH 還在）。真的 Claude Code（haiku，一次）：門檻設 100000，灌到 208,839 token 後自動壓縮成 939，之後還答得出開頭交代的暗號；前兩次壓縮回報 failed（單則訊息就超過門檻的人工情況），第三次成功。本機 claude 2.1.347 的程式裡找得到這個變數名。結論：會在門檻壓縮；省多少要上線後看（改之前量到一輪內 3 萬長到 28 萬）。</p>
<p><b>commit</b>：e0f4243a（合併 5058a4f6）</p>

### 待搬：M6-省token.4 browser 的 open 直接帶回頁面文字（不用做）
<p>12-11 的 6788da2b（M4-31.2）已經做了。正式紀錄裡 open 之後緊接 read 37 次、screenshot 61 次全部在 12-11 以前，之後 0 次。沒有改程式。螢幕工具的一步多動作（batch，2～16 步）也早就有。</p>

### 待搬：make check-all 在這台卡在真瀏覽器下載測試
<p>12-15 在 main（c7a7103f）跑 make check-all：靜態、全部單元測試、文件、doctest 都過，停在 crates/browser/tests/web/real_download.rs 的 real_a_chromium_downloaded_after_asking_opens_a_page：「瀏覽器開不起來：exited at once (signal: 6 (SIGABRT) (core dumped))」，單獨重跑一樣。這批沒有碰 crates/browser；還沒查是不是這台（Linux 7.0）跑不動釘住的那版 Chromium。其餘步驟（其他真測試、全套 e2e、真桌面、覆蓋率）另外接著跑，結果見回報。</p>
<p><b>其餘步驟的結果（12-15，main c38155d1，PROPTEST_CASES=1024）</b>：</p>
<p>真測試：只有上面那個 Chromium 下載測試失敗，其他都過。</p>
<p>全套 e2e：271 過、8 失敗。單獨重跑後 flows（幀率 49.7 對 50）、gateui（停止 Bot）、messages（重新產生）會過，算負載。expand（desktop、phone）、memory、outputs（預期「58 token」實得「174 token」）、railmenu（寬 112 對 90）、zz-acp-client 每次都失敗；在這批之前的 b42e4465 上跑同樣五個規格檔，失敗的是同一組、同樣的數字，所以不是 M6-省token 造成的，是原本就壞的（這幾個規格最後改在 12-03～12-09，main 在 12-13 進了很多改動）。待開修正票。</p>
<p>真桌面：15 過、6 失敗（存檔對話框等不到「File Chooser」、這台沒有 localc、檔案管理員改名和拖曳、瀏覽器登入、貼上）。這批沒碰 crates/screen；沒重跑、沒在舊版對照。</p>
<p>覆蓋率：core 96.3%，下限 97%，其他都過。沒測到的行在 12-13 進來的 rules/ledger.rs（27 行）、ui_surface.rs（22）、ag_ui.rs（21）；這批在 core 只加一個常數。待補測試。</p>

### 待搬：把 main 的 check-all 修回綠（M6-修綠）
<p><b>來源</b>：使用者 12-16：「其他的也要繼續看有沒有好 幫我看」。</p>
<p><b>怎樣算完成</b>：①./scripts/e2e.sh expand.spec.ts memory.spec.ts outputs.spec.ts railmenu.spec.ts zz-acp-client.spec.ts 全過；②make coverage 的 core ≥ 97%；③real_a_chromium_downloaded_after_asking_opens_a_page 過，或寫清楚是這台的什麼原因；④make real-desktop 失敗的 6 個情境逐個有原因（程式壞了就修，這台缺東西就寫明）。</p>
<p><b>子任務</b>：.1 expand／railmenu／memory 三個畫面規格（分支 fix-e2e-web）；.2 outputs／zz-acp-client（分支 fix-e2e-server）；.3 core 覆蓋率補測試（分支 core-cov）；.4 Chromium 下載測試；.5 真桌面 6 個情境。</p>
<p><b>決定紀錄</b>：每個失敗先找是哪個 commit 改了行為、那個改動是不是有意的（commit 訊息、INVARIANTS、規格）；有意的才改測試，不是就改程式；看不出來就停下來回報，不准只把預期值改成現在的值。</p>
<p><b>結果（12-16）</b>：①五個規格 21 passed；②make coverage 全過，core 96.3% → 99.2%；③Chromium 在這台仍失敗（系統擋沒有 AppArmor 設定檔的沙盒），訊息改成白話原因，不關沙盒；④真桌面 15 過 6 敗 → 20 過 1 敗（剩這台沒裝 LibreOffice Calc）。修後沒重跑整個 check-all。</p>
<p><b>.1</b>（c3e373c9、6c617de2、ae7b65c2）<b>改了</b>：web/src/ui/usePlacement.ts、features/shell/shell.css、web/e2e/memory.spec.ts。<b>決定</b>：彈出選單用 offsetWidth 量（開啟動畫的縮放讓量到的寬少 4px，選單超出視窗）；單數釘選的最後一格寬度照半格算；memory 規格只在筆記內文找字。<b>驗證</b>：railmenu／memory／expand 17 passed。</p>
<p><b>.2</b>（7a3ff965、3ea5169d）<b>改了</b>：web/e2e/outputs.spec.ts、zz-acp-client.spec.ts（只改規格）。<b>決定</b>：12-13 收緊「改了沒回頭確認」（INV-rule-1）是有意的，劇本補上讀回那一步；程式沒壞。<b>驗證</b>：修前那一輪 5 次 model.call、2 次 rule.hit 153；修後五個規格 21 passed。</p>
<p><b>.3</b>（47dd19bd）<b>改了</b>：crates/core 的 rules/ledger、ui_surface、ag_ui、budget、presentation、rules/cond 只加測試。<b>驗證</b>：core 96.3% → 99.2%（3569/3597）。</p>
<p><b>.4</b>（230eb0cb）<b>改了</b>：crates/browser 的 error.rs、launch.rs、tool.rs、words.rs（＋測試）。<b>決定</b>：系統擋沙盒時回 UsernsBlocked、不退回 headless、不加 --no-sandbox，告訴使用者裝系統的 Chrome／Chromium。管理頁還看不到這個原因（另開票）。</p>
<p><b>.5</b>（5cd58e9a、42956c51、830a9ecd）<b>改了</b>：crates/screen/src/x11.rs 的拖曳（起點終點各停 120ms、16 步）、computer_eval 的 harness／files／office／shop。<b>決定</b>：情境改成認 GNOME 46 的視窗標題和 Nautilus 改名流程；harness 其他地方還假設 Hyprland（另開票）。<b>驗證</b>：真桌面整套 19 passed、2 failed。</p>
<p><b>.6</b>（e1664728、7b015190）<b>改了</b>：crates/gate/src/risk_tests.rs、crates/agent 的 test_support/scripted.rs、turn/batch_tests.rs。<b>決定</b>：測試改成等事件，不靠牆上時間；產品順序沒錯。<b>驗證</b>：gate 高負載 30 次，修前敗 1、修後 0。兩個 commit 的署名行黏在標題後面（不改歷史，未修）。</p>
<p><b>.7</b>（6b5f95cf、f1111077、3e07ef78）<b>改了</b>：crates/screen/src/x11.rs、新檔 x11/typing.rs、x11/typing_tests.rs；scripts/coverage.sh 和 AGENTS.md（x11/ 跟 x11.rs 一樣只能連真桌面，不算覆蓋率）。<b>決定</b>：X11 打中文原本一字借一個空鍵、按完立刻還，剛開的 LibreOffice Writer 來不及讀對映就掉字；改成整串的字先各綁一個空鍵、等 150ms 再按、打完 300ms 才還，空鍵不夠退回舊做法。情境維持一次打完整串（6b5f95cf 的一字一步已在 f1111077 改回）。沒量新酷音輸入中的情況。<b>驗證</b>：real_desktop_typing_chinese_into_a_new_writer_loses_no_character（新開 Writer 20 次打「評測標題」）修前 20/20 錯、80 字掉 40；修後 0/20。docx 情境在 main 上 1 passed。</p>
<p><b>還沒做</b>：替下載的 Chromium 裝 AppArmor 設定檔（要 sudo）；Calc 情境（要裝 LibreOffice Calc）；修後完整 check-all 一次。</p>

### 待搬：工作資料夾可以刪、聊天顯示 Bot 動過的檔案（M6-檔案）
<p><b>來源</b>：使用者 12-16：「檔案管理不夠好用，應該要可以刪檔案，刪資料夾等功能，聊天要顯示檔案」。問過後的答案：刪的是「工作資料夾裡的」；要「多選一次處理」，這次「先只做刪除」；「確認後直接刪」（不做垃圾桶）；聊天是「在聊天視窗出現」（監督者的理解：Bot 這一輪新建、改過的檔案在回答底下列成卡片，可點開看和下載；待使用者驗收時確認）。</p>
<p><b>怎樣算完成</b>：①檔案頁「工作資料夾」每一列可以刪（檔案和資料夾），可以勾多個一次刪，刪之前跳確認（寫明幾個、救不回來），刪完清單更新、其他分頁跟著更新；②刪除只會動到那個 Bot 工作資料夾裡面的路徑（資料夾本身、外面、私有路徑都拒絕），有屬性測試和一條新的 INV；③每次刪除寫一筆事件；④聊天裡 Bot 用 edit 新建或改過的檔案在回答底下出現卡片（和 send_file 的卡片同一種外觀），點開預覽、可下載；檔案已不在時卡片說明已不在；⑤兩邊各有 e2e 規格和 1440×900、390×844 截圖。</p>
<p><b>這次不做</b>：垃圾桶和還原、改名、搬移、新資料夾、上傳、多選一起下載；檔案頁上面那份「交付的檔案」清單的刪除；手腳機器上的工作資料夾（現在就只列主機）；shell 指令產生的檔案（沒有可靠的清單，不猜）。</p>
<p><b>子任務</b>：.1 伺服器 POST /api/workdir/delete＋事件＋INV（分支 files-delete）；.2 工作資料夾畫面：列上的刪除、多選、確認框（同一分支）；.3 聊天回答底下的檔案卡片（分支 chat-files）。</p>
<p><b>不蓋違建</b>：確認框用 ui/Dialog、勾選和按鈕用 ui/ 現有元件；聊天卡片沿用 FileCards 的外觀和 FilePreview，網址用現有的 /api/workdir/file，不新增表、不新增設定。</p>
<p><b>.1</b>（b2a1a88b）<b>改了</b>：crates/server/src/api/workdir.rs、新檔 workdir/delete.rs＋delete/tests.rs、core 的 events/kinds/admin.rs 和 catalog、docs/INVARIANTS.md（INV-workdir-1）。<b>決定</b>：路徑自己解析（絕對路徑和 .. 一律拒絕、中間資料夾要在工作資料夾裡、最後一段不跟符號連結）；私有路徑和裝著私有檔的資料夾拒絕；一次最多 500 個；每次寫 workdir.deleted 事件。這個 commit 混進了 .2 的一部分網頁檔（agent 用了 git add -u，不改歷史）。<b>驗證</b>：cargo test -p anybot-server --lib workdir 6 passed（含屬性測試）。</p>
<p><b>.2</b>（1a9a0980、審核後修改一次）<b>改了</b>：web/src/features/files/WorkDirBrowser.tsx、新檔 WorkDirDeleteDialog.tsx、新元件 ui/Checkbox、ui/toastStore.ts（加 toast.done）、i18n、web/e2e/workdir-delete.spec.ts、outputs.spec.ts（找列的寫法）。<b>決定</b>：確認框用 ui/Dialog，沒加進 expand.spec（不是 usePlacement 擺的彈出）。<b>驗證</b>：vitest 檔案功能 31 passed；main 上 workdir-delete／chat-files／outputs 三個規格 6 passed；截圖 target/review-1216/workdir-delete-*.png。</p>
<p><b>.3</b>（cef6fc15）<b>改了</b>：web/src/features/chat 的 editedFiles.ts、EditedCards.tsx、FileCards.tsx 等、i18n、web/e2e/chat-files.spec.ts。<b>決定</b>：只認 detail 是 diff、路徑在工作資料夾裡的步驟；同路徑也 send_file 了就只留 send_file 那張；超過 6 張收起；點卡片先問檔案在不在。</p>
<p><b>.4</b>（a399a1de）<b>改了</b>：crates/provider/src/acp（permission.rs、host.rs、turn.rs，新型別 FileEdit）、crates/agent/src/turn/host.rs＋新檔 host/acp_edit.rs、tools 的 paths::shown（從 files 搬來共用）、StepResult.tsx（空 diff 不畫框）、假外接 Agent、測試。<b>決定</b>：外接 Agent 的 edit 類呼叫回報完成時帶和內建 edit 一樣的 diff 細節；權限、步數、用量、送出的文字都沒動。diff 文字是自己寫的小函式（agent 沒有 similar），之後可以和 files 的合成一套。<b>驗證</b>：provider acp_edit 5 passed、agent host_tests 19 passed、e2e 用假外接 Agent 出卡。對過這台裝的 claude-agent-acp 0.113.0：編輯回報的 content 是 {type:"diff", path, oldText, newText}，和程式讀的一致。</p>
<p><b>還沒驗過</b>：真的 Claude Code／Codex／Gemini 跑一輪（要用使用者的額度，等使用者說）；真資料複本上親手試；修後的完整 check-all。已知：Claude Code 整份覆寫已存在的檔案時卡片可能寫「新建」。</p>

### 待搬：Bot 更主動畫圖文，但存的和帶的更少（M6-圖文）
<p><b>來源</b>：使用者 12-16：「針對 AGUI 或者是說在頁面裡面畫，輸出圖文並茂的部分…讓 agent 回應的時候更加主動地做這件事，畫出來都更豐富一點，但存在資料庫的用量可以少一點，帶上去記憶用量也是」。問過後：主動程度選「有料就畫」（有比較給表、有數字趨勢給圖表、有流程給流程圖、有步驟給清單卡；簡答維持純文字；只用真資料）；舊圖「縮成一行」（最近的完整、更早的帶給模型時縮成一行，要改舊圖時讀回原文，畫面不變）；資料庫「圖文＋查大戶」（大戶先給數字和做法，使用者點頭才動）。</p>
<p><b>現況（12-16 量正式資料，只讀）</b>：203 個回答，42 個有表格，只有 5 個有圖或互動卡（mermaid 2、widget 3；widget 平均約 3KB）。事件內文共 13MB：tool.finished 5.2MB、step.prompt 3.1MB、tool.call 1.0MB、gate.decided 0.86MB、text.done 0.47MB；資料表 events 21MB、event_search_data 10.8MB。`anybot-ui` surface 那條路 0 筆（提示詞沒教），presentation.decided 62 筆。</p>
<p><b>怎樣算完成</b>：①同一組題目（husky，真模型）改前改後各跑一次：該畫的題目有圖文的比例上升、簡答和「請用純文字」的題目維持純文字、圖表裡的數字和題目給的一致；固定提示詞 token 不增加（預算只能降）。②一段有舊圖的長對話，改前改後送給模型的 token 兩個數字；舊圖縮成一行後 Bot 仍讀得回原文（測試證明）；不打破 INV-ctx-2（前綴穩定）。③資料庫大戶的報告：每一項多大、為什麼、能怎麼縮、風險，不動程式。</p>
<p><b>子任務</b>：.1 提示詞「顯示方式」改成有料就畫＋偏好精簡寫法（分支 rich-prompt）；.2 舊圖在帶給模型時縮成一行（分支 rich-history）；.3 資料庫大戶和圖文機制盤點（只讀報告）。</p>
<p><b>不做</b>：不加新工具、新設定、新畫面元件；不為了畫圖多叫模型。</p>
<p><b>.3 盤點結果（12-16，只讀）</b>：資料庫 42MB（約 8.5 天）。events 21.1MB（內文照存 15.6MB、頁內空洞 4.2MB）、event_search_data 10.8MB（trigram，tool.finished 佔 51%，只有任務清單的文字篩選在讀）、空閒頁 2.8MB。step.prompt 每輪第一步存整份，90.6% 和上一份重複；gate.decided 4919 筆約 98% 是 allow_all 空紀錄，只有 ablation 讀 risk；pack_old 用字元數判斷，180 筆 ≥4096 位元組的舊結果沒壓縮；presentation.decided 62 筆內容全同、沒人讀；anybot-ui surface／A2UI 用過 0 次、Bot 叫不到。gate.decided、tool.call、step.model、memory.carried、model.call、tool.started、text.done 沒有任何清理。</p>
<p><b>.2 決定（12-16）</b>：量了三種縮法（假模型、專案估算器、各一次）：純聊天 12 輪每步總和 現況 26154／一律縮＋讀得回 22491／界線前才縮 33195（前綴重寫 0／0／2 次）。使用者原本選「最近的完整」，數字顯示比現況貴，監督者改用「一律縮＋read_result 讀得回」，已告知使用者。</p>
<p><b>使用者 12-16「好你幫我改吧」</b>：同意做「不影響功能」的六項。子任務（分支 db-slim，一項一次 commit）：.4 修 pack_old 字元／位元組；.5 event_search 不收沒有可搜文字的 kind；.6 step.prompt 跨輪只存差別；.7 gate.decided 的 allow_all 空紀錄不寫；.8 presentation.decided 不再寫（先改 INV-ui-2）；.9 空洞回收（tidy 的門檻；正式資料庫的整理等使用者說要重啟主機時做）。<b>不做</b>：任務搜尋不收工具結果、更早截短、縮短保留天數、刪 surface 那條路（都要使用者另外同意）。</p>
<p><b>.2</b>（990c9435）<b>改了</b>：新檔 crates/agent/src/prompt/figures.rs＋測試、prompt.rs、prompt/steps.rs、words.rs（figure_gone）、crates/files/src/read_result.rs、docs/INVARIANTS.md（INV-ctx-3）；刪掉 compact_widgets。<b>決定</b>：300 字以上的 widget／chart／mermaid／markmap 圍欄帶給模型時一律一行，read_result 用回答的 seq 讀回（限同一討論串），工具說明沒動。<b>驗證</b>：屬性測試（PROPTEST_CASES=1024）過；husky「改三月數字、其他不變」指定 3 次全過，另跑 15 次過 14；量測數字在 figure_measure_tests.rs 檔頭。ACP 有 session 時只送新訊息，縮圖只在新 session 第一輪有用。</p>
<p><b>.4</b>（e389513b）pack_old 改用位元組判斷，遷移 0081；複本上 tool.finished 內文 6,038,926 → 5,603,830 位元組。<b>.5</b>（2dd40f03）遷移 0082，任務搜尋索引不收 gate.decided／model.call／tool.started／presentation.decided；索引列 23,576 → 12,443，但空間只從 11.21MB → 11.07MB（大頭是 tool.finished，沒動）；只出現在這四種欄位名或固定值的字搜不到（error、allow、tool 的任務數變少，是原本的誤中）。step.model 沒排除（沒證明）。<b>.6</b>（247440d3）每輪第一步的 step.prompt 存和上一份的差別（store/src/prompt_chain.rs、agent/src/turn/prompt_log.rs），清理前把依賴的改存整份，舊格式照讀；模擬套在 704 筆舊紀錄：壓縮後 2,935,023 → 1,399,636 位元組（新資料才會省）。<b>.8</b>（c0f53c4b）純文字回答不寫 presentation.decided，INV-ui-2 同次改。<b>.9</b>（c295a9d7）空閒頁回收門檻 4MB 且 1/4 → 1MB 且 1/10。<b>複本總表</b>：42,356,736 → 39,399,424 位元組（-7%）；再做一次完整 VACUUM 約 36.8MB（量到 0.27 秒），沒實作。main 上 cargo test -p anybot-store 390 passed。</p>
<p><b>.7 沒做，等使用者決定</b>：INV-risk-3 寫「權限閘每次真實決策（gate.decided）…都記錄對應的 risk 分級」，FR-gate-22「決策記成活動紀錄一筆」；allow_all 的空紀錄不寫會直接違反。要做得先改這兩條，並替 ablation 的 R0～R3 計數找來源。</p>
<p><b>.1 進行中</b>：第一版（d4c3317b）在 husky 12 題上量不出更主動（該畫的 8/8 → 8/8），還把幾條無關的行為規則改短；已退回：還原 words.rs、加「可畫可不畫」的自然題組重量。</p>
<p><b>.1</b>（d4c3317b、889dcbd2、d16e90f5）<b>改了</b>：crates/agent/src/prompt.rs 的 RENDER_NOTE、prompt/tests.rs、新的真模型評測 prompt/render_eval_{cases,judge,}_tests.rs（eval_render_note_draws_when_there_is_something_to_draw；不叫 real_：約 200 次模型呼叫，在 check-all 裡把 husky 擠到別的真測試逾時，改成改字句時手動跑）、scripts/prompt-budget.json、scripts/check-prompt-budget.mjs、AGENTS.md。<b>決定</b>：字句改成「解釋、比較、規劃、回報時,能用圖或卡一眼看懂就畫」加每種內容對應的畫法，自由 widget 最後才用；三處功能說明（長報告用 page、ab-filter 的 data-tag、ab-quiz 的 correct feedback）保留；words.rs 沒動。固定提示詞上限 server 7512 → 7525（使用者 12-16：「好啊要調整到可用」），agent 1303 → 1177；預算檢查加出口：使用者決定調高時在預算檔 raises 記一筆（只能加不能改）。<b>驗證</b>（husky、每題 3 次取多數、同一次跑的舊字句對新字句）：可畫可不畫 12 題有圖/卡 9 → 11（舊字句歷次 6～9，新字句歷次 11～12）；工具回報 4 題 2 → 1（歷次舊 1～2、新 1～3，量不出差別）；直接給資料 8 題 8 → 8；不該畫 8 題維持純文字 7 → 7（那一題新舊都畫表）；圖文區塊平均 866 → 553 位元組。結論：可畫可不畫的題目變多，其餘量不出差別。限制：husky 不是 Claude Code；ACP 只在 session 第一輪送這段提示詞；題目是自編的。中間一版（為了不調上限把字縮短）工具回報掉到 0/4，沒採用。量測紀錄 target/review-1216/render-eval/。</p>

<h2>M6-額度：任務沒做完就無聲停掉（待搬）</h2>
<p><b>現象</b>（使用者 12-17：「掌舵人他任務沒做完就斷掉了」）：正式資料（只讀）12-16 23:10，掌舵人用 ask_bot 叫審稿 Bot；審稿 Bot 正常做到第 40 次模型呼叫，第 41 步沒呼叫模型就結束（turn.ended reason=stopped、text.done interrupted），掌舵人拿到「被停止了，沒有回答」，自己那一輪（已過 835 秒）下一步也同樣結束。沒有任何卡片或訊息。同樣的還有 12-14、12-16 的 bot 4、bot 8（都停在 41 步）和掌舵人 602、640、786 秒那幾輪。</p>
<p><b>根因</b>：crates/agent/src/turn/start.rs 給每一輪 ResourceBudget::tool_task()（主呼叫 40 次、牆上時間 600 秒（等工具、等別的 Bot、等使用者按核准都算）、輸入 200 萬、輸出 12 萬 token）；turn/call.rs 的 call_models 在 reserve_main_call 失敗時回 ModelEnd::Stopped，等於無聲停止。和使用者看得到的設定「單次最多步數」（預設 8000，到了出「要繼續嗎」卡）互相矛盾。b135789e（12-13，M1-T3.1）加的。</p>
<p><b>設計</b>：①一輪的額度不設主呼叫次數和牆上時間（步數已由 bot.max_steps 和它的卡片管；時間不是成本，等待不該算），只留 token 上限。②token 額度用完不再當成停止：走現有的暫停卡（loop.paused kind=limit，reason 說明是額度），按繼續就再給一份額度，按停止才停；/goal 開著時和步數上限一樣自己加。③INV-budget-3：額度用完不會無聲結束一輪。<b>不做</b>：新的設定、新的卡片種類。</p>
<p><b>怎樣算完成</b>：測試「一輪 45 步的工具任務做得完」「一個工具等 11 分鐘後下一步照常」在修之前失敗、修之後通過；token 用完出卡、繼續後做完；網頁卡片顯示額度的字（e2e 截圖）。</p>
<p><b>M6-額度 設計改了</b>（使用者 12-17：「應卡住的地方應該只有一個…就是 8000 步那個」）：不留 token 上限、不做 token 卡；任務額度整個刪掉，會停下來問的數量上限只留 bot.max_steps。</p>
<p><b>.1</b>（14bf4231，合併 5c11bf3a）<b>改了</b>：刪 crates/core/src/budget.rs、budget/props_tests.rs；agent 的 turn/step_log.rs（ledger、reserve／reconcile）、start.rs、call.rs（reserve 失敗回 Stopped 那段）、context.rs；docs/INVARIANTS.md 刪 INV-budget-1、2，加 INV-turn-4；新測試 turn/budget_tests.rs；agent 的 dev-dependencies tokio 加 test-util。<b>決定</b>：沒有上限的帳本是死程式，整個刪；每輪用量仍記在 turn.ended 的 usage。context_tests/batch_tests.rs 兩個測試原本靠 40 次上限才停得下來（假模型數「請求裡的工具結果數」，舊結果收起後會變小），改成自己計步。<b>驗證</b>：45 步的一輪、工具等 11 分鐘後、累計輸入超過 200 萬 token 三個測試修前都是 left "stopped" right "done"，修後 3 passed（第二個修前要把計時換成 tokio 的時鐘才推得動，那個暫時改動沒進 commit）；main 上 anybot-core 145 passed、context_tests 過。<b>沒做</b>：ask_bot 叫的 Bot 停在卡片 30 分鐘沒人回時，叫它的 Bot 拿到什麼結果，沒追。</p>

<h2>M6-流程審查：帳號發文的寫稿→審查→確認→發文流程（待搬）</h2>
<p><b>需求</b>（使用者 12-17）：五個帳號各有人設、記憶、發文規則檔；寫稿和審查都要查檔；發送前使用者同意，同意後 AnyBot 發；記憶由 Bot 自己累積。<b>結論</b>：現有工作流做得到，不加功能；修兩個會害到這條流程的問題。</p>
<p><b>.1</b>（346e136d）<b>改了</b>：crates/flows/src/engine/review_tests.rs、web/e2e/flowReview.spec.ts。<b>驗證</b>：素材另拉一條線到條件卡片時審查 Bot 拿到 3 個檔和稿；拿掉那條線只剩寫手交出的檔；否走通知、發文和記憶不執行；是停在等你確認，確認後才發。e2e 用真 husky，1 passed，截圖 target/review-1217/review-{canvas,waiting,done}-1440.png。限制：e2e 的素材檔 id 是不存在的檔（檔案頁沒有上傳 API），真的檔有沒有送到只有引擎測試證明。</p>
<p><b>.2</b>（ad456ce3，合併 6c93a90b）<b>改了</b>：flows 的 words.rs（after_check 多收是／否）、engine/step.rs（Done.reason）、engine/drive.rs（紀錄的 why 沒有 stop 時放 reason）。<b>決定</b>：「是」往下傳原輸入不加理由（否則發文 Bot 可能把審查意見發出去）；「否」理由放最前面（輸出卡片的「{結果}」取第一行，通知才看得到理由）；理由留在這一步的紀錄，RunLog 本來就顯示 why，畫面沒改。<b>驗證</b>：兩個測試修前失敗（通知只有觸發文字；發文 Bot 收到「判斷的理由：符合人設」），修後通過；屬性測試（是＝輸入不變、否＝第一行含理由且保留整段輸入）過；main 上 anybot-flows 88 passed。<b>沒做、要另外排</b>：回頭的線（審查不過退回重寫）存檔就被 graph.rs 的 Circle 擋；記憶卡片拿不到原稿（只有發文 Bot 的回答）；往下傳的文字混著觸發那句話。</p>

<h2>M6-操作打磨：螢幕操作更快、更穩、不跟使用者搶（待搬）</h2>
<p><b>來由</b>（使用者 12-17）：讀了兩個開源的語音＋螢幕代理（Opensky、Freefall，下載在 target/tmp/ 當資料、沒執行），「抄寫優點就好，補我缺的地方」「邊做邊執行很值得」；之後定案「語音跟即時串流先不做，其他你就幫我做吧」。底層不換（它們也是無障礙樹＋原生輸入，我們收的元件種類和範圍比較多）。</p>
<p><b>現況的數字</b>：真桌面評測純腳本（不經模型）每個動作中位數 2.2～2.4 秒（12-16 scoreboard：wheel 6 步 9.9 秒、copy-paste 28 步 75.7 秒、x 21 步 42.4 秒）。crates/screen/src/screen.rs：settle 80ms、SETTLE_MAX 2200ms。</p>
<p><b>拆成六步</b>（一步一個子任務；.1 和 .5a 可同時，其餘在 screen crate 裡依序做）：</p>
<ul>
<li><b>.1 計時</b>：每個螢幕動作記六段時間（動手前看畫面、過權限閘、送輸入、等畫面有反應、讀元件、組回覆），進評測 scoreboard；不改行為。完成＝真桌面跑三個腳本情境，報告每段的中位數，講得出 2 秒多花在哪。</li>
<li><b>.2 等畫面有反應就往下</b>：依 .1 的數字改最大的那一段。完成＝同三個情境改前改後的每步中位數，結論四選一；全部情境照樣通過。</li>
<li><b>.3 動手前後的防呆</b>（Opensky guard）：讀不到元件的地方，點之前比對目標附近那一小塊畫面和 Bot 看到時一不一樣；點了完全沒反應就說「沒看到效果，不要重複、不要當成功」，並擋同一個動作立刻重送、停掉同一批剩下的。完成＝測試修前失敗修後通過（假螢幕），真桌面情境照過。</li>
<li><b>.4 使用者優先</b>（Freefall InputArbiter）：Bot 操作時使用者動滑鼠或鍵盤 → 取消還沒做的、放開按住的鍵、等使用者靜止 1.5 秒自動接回並告訴模型先重看；連按兩次 Esc 全停。Linux X11 用 XInput2 raw 事件、來源是 XTEST 裝置的算自己的。其他系統列表寫清楚做得到什麼。完成＝真桌面測試（xdotool 以外的方法模擬不到真人輸入的部分寫明）。</li>
<li><b>.5 邊寫邊執行</b>：a 模型服務把工具參數逐段送出（各協定、各家列表）；b 對話引擎和 batch：一步多動作時，每寫完一個動作就做。規則：完整寫完才執行、檢查可同時但動手照順序、任何一個出事後面全丟並關掉模型輸出、重試對不上就停這一輪。沿用現有的「做完應該出現什麼」和元件編號過期檢查，不抄它的旁路判斷模型。完成＝假模型慢慢吐第二個動作時第一個已經做完的測試；真模型一個情境改前改後的總時間。</li>
</ul>
<p><b>不做</b>：語音、即時串流畫面（使用者說先不做）；用視覺模型猜座標來點；螢幕上畫圈；不經模型的即時指令（對聊天下指令的價值小，另議）。</p>
<p><b>卡住的出口</b>：同一步試兩種修法都不行就寫下共同假設並直接驗證；真桌面情境因這批改動退步就先還原那一步再查。</p>

<h3>M6-操作打磨：.1、.5a 紀錄和 .5b 的設計（待搬）</h3>
<p><b>.5a</b>（abf563b1，合併 f0722c7a）：<code>Event::ToolArgsDelta{id,name,delta}</code>，OpenAI 相容和 Anthropic 會送，ACP 外接 Agent 不送（它們自己執行工具）；INV-provider-1；對話引擎先忽略。驗證：anybot-provider 180 passed，兩個屬性測試過。</p>
<p><b>.1</b>（0511db0e，合併 c595dbf7）：<code>crates/screen/src/clock.rs</code> 九段排他計時，評測 scoreboard 報每段。真桌面各跑一次（報告留在 target/review-1217/clock/）：每步中位 wheel 2297／copy-paste 2411／x 2048 ms，其中 <b>read（後端讀元件）佔 48～55%，中位 1.3～2.0 秒</b>；glance＋nap 20～30%；gate、outcome、reply 不到 1%。三個情境都在「滾輪後標題沒變」失敗，改之前的程式也一樣（.2 一起查）。</p>
<p><b>.5b 設計（監督者定案，依唯讀規劃）</b>：</p>
<ul>
<li>工具介面：<code>ToolContext</code> 多一個可選的項目來源 <code>more</code>，<code>Tool::items_field()</code> 宣告哪個陣列可逐項（預設沒有）；工具自己往下拉。權限閘、permit、包在 computer 外面的三層都不用改，batch 結果文字由同一個函式產生。不做 begin/item/end 新介面，也不讓 agent 拆小呼叫。</li>
<li>併行：只改 <code>attempt_inner</code> 的迴圈，提前執行期間串流事件先收進緩衝（先例：ACP 的 serve_host_call）。迴圈核心現在 492/500 行，新程式放 <code>turn/early.rs</code>。</li>
<li>事件：一個呼叫仍是一筆 tool.call／started／finished；<b>tool.finished 一定寫在點名它的 step.model 之後</b>（否則重播的 prompt 會壞），提前的結果先留在記憶體。</li>
<li>決定：①片段送出後斷線不再整個請求重來（<code>is_output</code> 算進 ToolArgsDelta；現在就有重複接片段的洞，當修正做）；②完整參數和已做的對不上：已做的寫成結果、這一步停下交回模型（不另加錯誤代碼）；③batch 禁止步驟／超過 16 步：提前執行時做到那一步才停（原本是整批不做）；④只有一步的 batch、欄位寫在 steps 之後、重複呼叫判不了的：不提前，走原路；⑤INV-op-4 要擴到「部分參數的未結束呼叫，之後以它開頭的同名呼叫也擋」，先改文件；⑥手腳（Mac）上的螢幕第一版不提前；⑦「整個呼叫寫完就先跑」（一步多個呼叫）另開，排後面：OpenAI 相容協定到最後才一起送，不受惠。</li>
<li>拆法：5b.1 介面和掃描器（行為不變）→ 5b.2 修正 provider 片段送出後不重來 → 5b.3 batch 逐項收 → 5b.4 對話引擎邊寫邊做 → 5b.5 中斷、截斷、復原 → 5b.6 真的量（改前改後）。新不變量 INV-early-1～5、INV-provider-2。</li>
<li>先量的風險：husky 和各家服務是不是真的把參數分很多片段送、模型是不是先寫 action 再寫 steps；不是的話這一層在那個服務上沒效果（5b.2 順便量）。</li>
</ul>

<h3>M6-操作打磨：.2、.5b1、.5b2 紀錄（待搬）</h3>
<p><b>.2</b>（4976eced 診斷、ff04d36e 拆檔、be9a2f57 滾輪修正、7839e913＋e972720f 2b）：診斷＝每個動作只讀 1 次元件，慢在「後面最多 3 個視窗每次都重讀」（前景一動、被蓋住的像素變了就判成有變），各約 0.5 秒串行。改＝只比對沒被前景蓋住的部分、整個被蓋住的不讀（INV-screen-3，屬性測試）。<b>驗證</b>（真桌面、debug 組建、同時段各 3 次，每步中位數 ms，改前→改後）：wheel 2072→1329、copy-paste 1777→992、x 1867→1062；read 1232～1296→527～600。結論：<b>變快</b>。限制：一台、3 次、debug 組建、跟桌面視窗排列有關。</p>
<p><b>滾輪 bug</b>：沒指定目標的滾輪挑「所有視窗裡最大的元件」的中心，落到測試視窗外使用者自己的 Chrome 上（實測落點 960,556）。修＝只算前景視窗裡的元件，沒有就用視窗中心。測試修前失敗、修後通過（含屬性測試，反例檔已 commit）。改前 9/9 次在這步失敗，改後 9/9 通過。</p>
<p><b>.5b2</b>（4e2c4ebc，合併 9ce08769）：<code>is_output</code> 算進 ToolArgsDelta；INV-provider-2。修前同一個請求打了 4 次、agent 出現 model.switched；修後 provider 185 passed。代價：參數寫到一半斷線不再自動重試。</p>
<p><b>husky 量測</b>（三個模型各 3 次，一次呼叫 5 個動作）：參數只分 3～4 大塊，5 個動作的結尾都在最後一塊；整個呼叫 0.7～1.4 秒寫完。<b>邊寫邊執行在 husky 上能省 0 ms</b>；外接 Agent 不受惠。Anthropic 等逐字串流的 API 沒量（要花錢）。</p>
<p><b>.5b1</b>（5f29c37e，分支 early-items，<b>沒合併</b>）：Items、ItemScan、items_field、ToolContext.more、INV-early-1，tools 97 passed。沒人用，等使用者決定 5b.3～5b.5 要不要做才合；不做就丟掉這個分支。</p>
<p><b>還沒做</b>：評測失敗時不關自己開的 Chrome（會殘留視窗、污染下一次的數字）；release 組建下 glance／nap 的實際時間；驅動讀前景視窗本身約 0.55 秒。</p>

<h3>M6-操作打磨：.4 紀錄（待搬）</h3>
<p><b>改了</b>：crates/screen 的 user.rs（Activity：最後一次使用者輸入的時間、靜止 1.5 秒、最多等 60 秒）、x11/watch.rs（XInput2 raw 事件，來源裝置名含 XTEST 的算自己的）、x11/wheel.rs、x11/typing.rs（動作中停）、screen/person.rs（動手前讓開）、batch.rs、tool.rs、clock.rs（新一段 yield）、Input／Backend 多 user_activity、FakeScreen 可模擬使用者；docs/INVARIANTS.md 加 INV-screen-6、7。commit 4efda1f2（4a）、d0e11c26（4b）。</p>
<p><b>決定</b>：x11rb 開既有的 <code>xinput</code> 功能（要 XInput2 raw 事件，沒加新套件）。只有真桌面（<code>x11::probe</code>）監聽，Bot 自己的 Xvfb 不看。X11 有 Activity 時，舊的「輪詢滑鼠位置」（FR-scr-17）不再用，只留給 Hyprland 這類 X11 以外取得位置的桌面（不是兩套並存：同一個「使用者在用」判斷，來源不同）。動手前等完後清掉上一次的畫面，走既有的過期路線（編號對不上就拒絕並給新清單、座標點擊走 INV-screen-4）。沒做：連按兩次 Esc 全停（要接對話引擎停止一輪）、螢幕上畫提示、新設定。</p>
<p><b>各系統</b>：X11＝這次做了；Wayland wlr／portal＝沒做（將來：wlr 沒有全域輸入事件，只能用 ext-idle-notify 問閒置時間，分不出自己；portal 看不到）；Mac＝沒做（將來：CGEventTap 看 kCGEventSourceStateID／來源 pid，要輔助使用權限）；Windows＝沒做（將來：低階 hook 的 LLMHF_INJECTED 旗標）。</p>
<p><b>驗證</b>：①真桌面（本機 TigerVNC :3，裝置 id 4、5 是 Virtual core XTEST，6、7 是 TigerVNC）用 <code>xinput test-xi2 --root</code> 加 xdotool 實測：XTEST 的事件 sourceid 都是 4／5；Bot 自己的 Input（X11 pointer／key／scroll）真送 5 輪，<code>real_desktop_own_input_is_not_taken_for_a_person</code> 通過；對照組（暫時把過濾拿掉）會失敗，證明事件真的收得到。②Xvfb 上（<code>real_xvfb_*</code>）：打字停在中途、滾輪停在中途、拖曳被打斷後滑鼠鍵放開，都過。③假螢幕整合測試 tests/screen/person.rs 7 個（等靜止後動手並重看、不停手的人 60 秒上限內回「使用者正在用」且沒送任何輸入、編號過期被拒、打字停在 3/5、batch 步驟間停、batch 打字被打斷）；user.rs 屬性測試 4 個。cargo test -p anybot-screen：lib 226 passed（1 個 xauth 的測試在這個 worktree 路徑太長 SUN_LEN 失敗，改之前就一樣）、screen 144 passed。④真桌面評測各 2 次全過，yield 段 0 ms、「a person stepped in」0 次，每步中位數（ms，第一次／第二次）：wheel 1317／1312、copy-paste 983／1015、x 1063／1269（基準約 910／920／1060～1330，量不出差別）。</p>
<p><b>沒驗證</b>：真人的輸入（沒辦法自動模擬：xdotool 走 XTEST 會被當自己的）：真的「使用者一動就讓開」只用單元層驗證了過濾和停手，沒有真人實機走過一次，請使用者在 Bot 操作時動一下滑鼠確認。對話引擎端沒接「連按兩次 Esc」。</p>

<h2>M6-外接 Agent 被擋就停（待搬）</h2>
<p><b>來由</b>（使用者 12-17）：「使用 Claude Code 方案只要東西沒有開啟（權限等）會直接停止，至少要跳出提示使用者要怎麼幫忙，你看一下水哥哥」。正式資料（唯讀）水哥哥 12-17 11:47 的對話：前兩輪 Claude Code 自己叫內建的 ToolSearch 被當成「沒問就動手」8 秒停掉、通知被收進「看過程」；第三輪寫檔到 <code>agents/&lt;對話&gt;</code>（在 AnyBot 自己的資料夾）被 own_data 擋，Agent 跟使用者說「你拒絕了」。</p>
<ul>
<li><b>.1</b> ebb183a9 修正：認 <code>_meta.claudeCode.toolName</code>，Claude Code 叫 AnyBot 自己的工具不再多算一步。修前 <code>a_call_is_the_own_server_by_its_real_tool_name</code> 失敗，修後 acp::permission 14 過。</li>
<li><b>.2</b> 346ed07b 修正：<code>acp/internal.rs</code> 白名單（claude：ToolSearch、ListMcpResourcesTool、Skill、ListAgents、TaskStop、SendMessage；四個條件全成立才算），INV-acp-1。其他 5 家空著，要錄到真的呼叫才列。</li>
<li><b>.3</b> 3afc2298 修正：<code>agent_acted_unasked</code>（帶做了什麼、去哪改）和新的 <code>agent_step_blocked</code>（AnyBot 擋的、不是你拒絕的＋原因）留在聊天裡；<code>Gate::block_why</code>；給模型的字不再說 do not try another way、指到工作資料夾。e2e <code>zz-acp-stopped.spec.ts</code> 過，截圖 target/review-1217/acp-stopped-notice.png。</li>
<li><b>.4</b> e12cd7d9 修正：<code>Request.cwd</code>＝Bot 的工作資料夾；有給 cwd 時 inside／confined 不再算 own，交給規則（INV-acp-2）；cwd 變了重開會話。修前 acp_cwd 兩個測試失敗、修後 3 過。</li>
<li><b>.5</b> af892466 修正：會讓外接 Agent 自動執行指令的設定檔（.claude/settings.json、settings.local.json、.claude/hooks/**、.mcp.json、.codex/config.toml、.codex/hooks*、.gemini/settings.json、.cursor/mcp.json、.cursor/hooks.json、opencode.json(c)、.opencode/**）寫入列為受保護（和 .git/hooks 同級，INV-risk-2 先改文件）。監督者決定，原因：Bot 能在工作資料夾寫這些檔讓外接 Agent 替它執行指令、繞過權限閘。gate 164 過。</li>
</ul>
<p><b>沒驗證</b>：沒用真的 Claude Code 跑；其他 5 家的設定檔名和內部工具沒對到原始碼；<code>agent_step_blocked</code> 沒有 e2e。<b>沒做、另議</b>：事後補問的核准卡（允許後原地接著做）；CLI 沒裝、金鑰不對、額度用完的訊息沒指到怎麼處理；使用者自己放在工作資料夾的專案設定照樣載入（不擋）。</p>
<h3>M6-操作打磨 .3、.4 紀錄（待搬）</h3>
<p><b>.3</b>（5156d387、37479654、bd964c14＋兩個修正，合併 0305a6d0）：座標點擊前比對目標附近 240×108（INV-screen-4）；點擊、打字、滾輪、開程式沒反應就明講並擋同一個動作重送，按鍵一律不判斷，滾輪沒反應 batch 不停（INV-screen-5）；評測失敗時收掉自己開的程式、前景防呆在 X11 有效。真桌面 6 次全過，每步中位數 wheel 908／920、copy-paste 928／919、x 1335／1059（量不出差別）。</p>
<p><b>.4</b>（4efda1f2、d0e11c26，合併 f1ab6191）：X11 用 XInput2 raw 事件分出使用者的輸入（XTEST 來源算自己的，INV-screen-6）；動手前等使用者靜止 1.5 秒、最多 60 秒，動手中停手並放開按鍵，batch 步驟間停（INV-screen-7）。真桌面 6 次全過、yield 0 ms、沒有誤判。<b>真人輸入沒有實機驗證</b>（要使用者自己動一下滑鼠確認）；Wayland、Mac、Windows、連按兩次 Esc 沒做。</p>

<h2>12-17 完整檢查和後續修正（待搬）</h2>
<p><b>來由</b>：M6-操作打磨、M6-外接 Agent 被擋就停 合進 main 後，在 main 跑一次 <code>make check-all</code>。</p>
<ul>
<li><b>硬碟滿</b>：第一次跑到 agent 的單元測試時硬碟剩 0，4 個測試因為寫不了暫存資料失敗（No space left on device），proptest 還往兩個反例檔各寫一行假反例（已還原，沒提交）。清掉增量快取、覆蓋率快取、兩條早已合併的舊 worktree、三個 <code>anybot-install-test…</code> Docker 資料卷（使用者同意）後重跑。</li>
<li><b>拖慢正式主機</b>：檢查跑 store 測試時，正式主機有請求等了 19.9 秒（13:47，日誌）。35653d7c 設定：<code>scripts/lowprio.sh</code>，<code>check</code>／<code>check-full</code>／<code>check-all</code>／<code>coverage</code> 一開始把 make 降到 nice 19、ionice 閒置；增量快取 40GB 改 20GB 就清。</li>
<li><b>開對話固定慢 0.1 秒</b>：742b3cdb 修正：<code>Prepared::peek</code> 記住上次的狀態，超過 5 秒才在背景重問，<code>recheck</code> 當場重問（INV-screen-8）。<b>驗證</b>：假驅動（每次 150ms）20 次 peek 改前 3.03 秒、改後不到 0.15 秒，結論變快；限制：只量一次、是模擬的，沒量真驅動和端點本身，要裝上正式主機後看日誌確認。修前 <code>peeking_at_a_ready_screen_does_not_ask_the_driver_each_time</code> 失敗、修後通過。</li>
<li>9dc65ee6 文件：<code>user.rs</code> 的說明連到私有常數，cargo doc 擋。</li>
<li><b>覆蓋率</b>：screen 96.8%（門檻 97）。1771146e 補 7 個測試（前景視窗範圍、後面視窗最多讀 3 個和沿用、被蓋住的不讀、陰影邊界位移），main 上量到 97.3%，22 個模組全過。</li>
<li>83b3dc37 修正：app 的 <code>second_instance_is_refused</code> 和 <code>a_service_finds_the_persons_own_programs_and_login_path_first</code> 偶發失敗（別的測試剛 fork 的子程序短暫佔住鎖和剛寫好的腳本；降優先權後更容易撞到），改成多等一下再試。各撞到一次，修後連跑三次過。</li>
</ul>
<p><b>檢查結果</b>：靜態、單元測試、文件、規格對照、覆蓋率過；e2e 287 個裡 284 過，<code>gateui</code> 停止 Bot、<code>messages</code> 重新產生兩個單獨重跑過（負載）；真桌面 22 個裡 20 過，<code>writer-docx</code> 單獨重跑過。</p>
<p><b>還沒過、不是這批造成的</b>：① <code>flows.spec.ts</code> 200 張卡片的流暢度（NFR-wf-1）：平移 48～50 幀，門檻 50，連跑 4 次都差一點，這批沒改工作流畫面，原因沒查出來，門檻沒動；② 真桌面 <code>a_sum_is_worked_out_in_calc</code>：這台沒裝 LibreOffice Calc，12-16 就是這樣；③ <code>real_a_chromium_downloaded_after_asking_opens_a_page</code>：這台系統不讓下載來的 Chromium 開沙盒。</p>
<p><b>正式主機看到的</b>：水哥哥請島圖（外接 Agent）產的圖存在 <code>agents/&lt;對話&gt;</code>，讀取和 send_file 都被 own_data 擋（M6-外接 Agent 被擋就停 .4 修的同一個根因）；使用者 12-17 14:53 自己裝了新版（裝到 <code>~/.local/lib/anybot2</code>，舊的還在 <code>/usr/lib/anybot</code>）。「請外接 Agent 產圖再送到聊天」沒用真的 Claude Code 驗過。</p>

<h2>M6-指令：/btw、/goal、/plan（待搬）</h2>
<p><b>來由</b>（使用者 12-22）：「做一下我要 /btw /goal /plan 這三個功能，你覺得可以怎麼做比較好，幫我做一下」。/goal、/plan 引擎已有，這次補缺口；/btw 新做。</p>
<ul>
<li><b>.1</b> 13d560c9 修正：<code>/goal</code> 換新目標、放棄目標；放棄計畫回到原本的目標，核准後不混進舊目標的驗收。<code>goal/mode.rs</code>、<code>goal/notes.rs</code>、<code>turn/plan.rs</code>；INV-goal-1，INV-step-1 改寫。</li>
<li><b>.2</b> 519e4940 修正：工作中送的指令自己開一輪，不再被當插話讀掉或變成提問卡的答案。<code>interject/command.rs</code>；INV-turn-5。</li>
<li><b>.3</b> 76c0d021：旁問後端 <code>aside.rs</code>、<code>POST /api/threads/{id}/btw</code>；INV-btw-1。</li>
<li><b>.4</b> df6e4166：目標列加「繼續做」「放棄目標」；050aba06：旁問卡、「/」選單把指令排最前、引用放在指令後面（放前面指令會失效）。</li>
</ul>
<p><b>決定</b>：①旁問不給工具、不寫進討論串，之前的問答只留在網頁，所以重新整理就沒了；想留下來按「帶進對話」。②旁問的用量算進服務和 Bot，不算進討論串。③不收附件（留在輸入框），群組回「群組聊天不能旁問」。④「放棄」類不管怎麼送都立刻停下正在跑的那一輪。⑤正在工作時 Enter 送 <code>/goal</code>、<code>/plan</code> 也會停下手上的工作馬上換（跟一般插話同一個鍵），要排隊用 Ctrl+Enter。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：.1、.2 的 9 個新測試在修之前 0 過 9 敗、修後全過。網頁單元測試、<code>btw.spec.ts</code>、<code>goal.spec.ts</code> 過；1440×900 和 390×844 截圖看過。</p>
<p><b>沒驗證</b>：這台沒有 husky 金鑰，沒用真模型跑過旁問和計畫；<code>composer.spec.ts</code> 需要 husky，跑不了；<code>make check-all</code> 沒跑。</p>

## 待搬：記憶地圖重做（12-22 檢查，第二批）

<p><b>來源</b>：使用者 12-22：「記憶的圖形畫太醜了，完全不能用（拉遠拉近等等，點進去仔細看）」，並選「五批全部照順序做」。</p>
<p><b>改了</b>：<code>web/src/features/memory/map/</code> 整個重寫（<code>groups.ts</code> 分組、<code>place.ts</code> 擺位置、<code>labels.ts</code> 名稱、<code>draw.ts</code> 畫、<code>useMapView.ts</code> 拖曳縮放、<code>MapPanel.tsx</code> 旁邊看筆記、<code>MapShow.tsx</code> 顯示設定）；新共用元件 <code>ui/ToggleTags</code>；<code>ui/ZoomBar</code> 從工作流搬出來共用；全畫面頁撐滿視窗高度（<code>ui/page.css</code>）；INV-mem-5、INV-mem-6。</p>
<p><b>決定</b>：①筆記照專案和人物分組：有 <code>[[連結]]</code> 或意思夠像（0.66 以上）才歸進去，其他的放「其他主題」這類。②位置直接算，不再用背景程式慢慢推開：同樣的筆記每次都在同一個地方，舊的力導向和 Web Worker 刪掉。③日誌預設收起來（一天一篇，太多）；搜尋或回覆用到的日誌還是會亮出來。④點一下在旁邊看，按「打開筆記」才進去；點一組會拉近那一組。⑤意思相近的虛線平常只畫打開的那篇的，要全部畫在「顯示設定」打開。⑥離開再回來，位置、縮放、種類、打開的那篇都記得；從回覆的「在地圖上看」進來不套用也不覆蓋。⑦點和字不隨放大等比變大。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：同一個動作（滾輪 20 下、每下 4 像素）修之前放大 16 倍（每下固定 1.15 倍），修之後 55% → 64%，1.16 倍。名稱不重疊、組不重疊、每篇剛好在一組用屬性測試。1 萬篇擺位置在 1 秒內（測試擋）。<code>memory-map.spec.ts</code>、<code>expandShared.spec.ts</code>、<code>flows.spec.ts</code> ：地圖和展開的規格全過；<code>flows.spec.ts</code> 其中一條要真的 husky，這台沒有，沒跑成。1440×900 和 390×844 截圖看過。</p>
<p><b>沒驗證</b>：手機雙指縮放只用模擬的觸控測過，沒用真手機；沒在使用者的真資料上看過（這台沒有）。</p>

## 待搬：全面檢查找到的錯誤（12-22 檢查，第一批）

<p><b>來源</b>：使用者 12-22：「檢查看看有沒有 Bug」。</p>
<p><b>改了</b>：後端 13 項（<code>crates/agent</code>、<code>store</code>、<code>server</code>、<code>machine</code>、<code>provider</code>、<code>screen</code>），網頁 24 項；一項一個 commit，看 <code>git log --grep 修正</code>。</p>
<p><b>決定</b>：①重新啟動時被切斷的回答、還沒開始處理的訊息會自己接著做；沒做完的背景指令直接告訴 Bot「沒有做完」，不假裝它還在跑。②手腳多一個連線訊息 <code>JobSeen</code>（主機說「這個結果我收到了」），舊版手腳看不懂會略過。③讀不到資料一律說「讀不到」並可重試，不當成空的。④撤銷 Bot 對筆記的修改時，後來又改過就不撤銷，請人到「版本」還原。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：每項的測試在修之前失敗、修之後通過。vitest 2049 個全過。3000 次工具呼叫的對話，動手前的檢查 539ms → 3.7ms（同一台、只量檢查本身）。新增不變量 INV-turn-6、INV-turn-7、INV-job-2、INV-job-3。</p>
<p><b>沒驗證</b>：這台沒有 husky、真桌面和真的遠端手腳，都用假的替身測。升級後第一次重啟，手腳上還在跑的指令會被誤報一次「沒有做完」。</p>

## 待搬：省 token 和記憶（12-22 檢查，第三批）

<p><b>來源</b>：使用者 12-22 檢查省 token 和記憶，准做提案 1～6、8；提案 5 的便宜模型和提案 7 沒做。</p>
<p><b>改了</b>：<code>crates/agent</code>（提示詞、思考程度、長度條、卡住分析）、<code>crates/memory</code>（帶哪些段落、每輪都帶的筆記、背景整理）、<code>crates/store</code>（費用、用量，遷移 0084、0085）、用量頁和記憶頁。INV-ctx-6～9、INV-mem-7～9、INV-usage-2、INV-usage-3、INV-curate-3。</p>
<p><b>決定</b>：①已經送出去的訊息不再改，快取才留得住。②同一段記憶在模型還看得到時只帶一次；短訊息只帶真的有關的筆記，不靠「好、繼續」這種詞表。③思考程度「自動」固定用「中」，做計畫或被要求換方法時才調高。④每輪都帶的筆記合計最多 2,000 token，放不下的標「放不下」，提到時用搜尋找。⑤使用者只說了幾個字就先不叫模型整理記憶，留到下次一起讀。⑥快取照各家公布的倍率算錢，同類有差別時取高的，所以標「估算」。⑦卡住時的分析接在這一輪後面問；沒寫出分析就照原本的方式再問一次。什麼時候算卡住沒有改。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>（token 都用專案自己的估算器，前後同一種量法）：</p>
<ul>
<li>摘要後的下一輪重送：10,202 → 101。</li>
<li>22 則訊息帶的記憶：4,058 → 976，該帶的 7 次都在。</li>
<li>短訊息規則（140 則沒看過的）：80 則不該帶的，誤帶 22 → 7；60 則該帶的，漏掉 26 → 30。</li>
<li>固定提示詞：6,141 → 6,096。</li>
<li>10 篇各 500 字的釘選筆記：5,070 → 1,589。</li>
<li>150 則「沒事」訊息，有 94 則不再叫模型整理。</li>
<li>卡住分析（做了 10 步、每步 1,000 字之後）沒用到快取的部分：14,467 → 174。</li>
<li>費用例子：$0.004 → $0.007625（以前快取算 $0）。</li>
</ul>
<p>改到的 crate 測試只有 server 一個失敗（<code>the_announced_address_is_the_one_the_page_used</code>），main 上也失敗：這台的 DNS 連不存在的網址都會給位址。vitest 2,051 個、相關 e2e 8 個全過。</p>
<p><b>沒驗證</b>：沒有真模型，省多少錢、回答品質和速度都沒量；「自動」固定用「中」之後，簡單對話的第一步可能慢一點。卡住分析現在用這一輪的思考程度（以前用最快的），可能慢一點、多一點輸出；沒寫出分析時會多問一次。記憶搜尋的考試（平常不跑）是 39/50，要 85% 才過，拿掉短訊息規則也一樣。</p>
<p><b>還沒做</b>：對話摘要、標題、卡住分析和看畫面的驗收檢查還沒算進用量頁。</p>

## 待搬：少按幾下、排版更乾淨（12-22 檢查，第四批）

<p><b>來源</b>：使用者 12-22：「一個步驟能做的我不要花到兩個」「有沒有更簡潔好看的排版」；刪除選「能復原的拿掉確認框，不能復原的仍先問」。</p>
<p><b>改了</b>：<code>web/src/ui/undoDelete.ts</code>（一按就刪＋復原）、聊天頁首、Bot 頁、新增 Bot、加模型、第一次設定、記憶筆記、自動化空頁、管理頁手機版、提示泡泡；<code>docs/UI.md</code> 一起改。</p>
<p><b>決定</b>：①Bot、對話、筆記、技能、工作流、模型服務、排程（和權限規則）一按就刪，下方 10 秒內可「復原」。秘密、互動頁面、工作資料夾裡的檔案、MCP 連線、分區刪掉救不回來，仍先問。②筆記點別的地方就存，按 Esc 放棄。③聊天頁首只留五個，其他收進「更多」。④提示泡泡放在右邊空白處，不蓋住內容。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：步驟數：新增 Bot 4 → 3、加模型 4 → 3、第一次設定 3 → 2、刪除少一次確認。vitest 2069 個全過；12 個 e2e 規格 36 個測試全過。1440×900 和 390×844 截圖看過。</p>
<p><b>沒驗證</b>：<code>memory.spec.ts</code> 的「背景整理的旁註」要真的 husky，這台沒有；沒有在使用者的真資料上試過。</p>

## 待搬：刪掉多餘的程式、補測試（12-22 檢查，第五批）

<p><b>來源</b>：使用者 12-22：「有沒有什麼多餘的，可以砍掉一半的程式碼」「有沒有沒有寫的測試要補上的」；問卷選了拿掉互動畫面（anybot-ui）和舊版資料匯入。</p>
<p><b>改了</b>：刪 <code>crates/legacy</code> 和匯入流程、原生互動畫面和只給它用的程式、沒人用的模組／路由／字串；包在工具外面的殼共用 <code>crates/tools/src/wraps.rs</code>。補了網頁和後端的測試，順手修了四個錯（見驗證）。</p>
<p><b>決定</b>：①產品程式少約 8,300 行、測試少約 5,200 行；沒有砍到一半，因為剩下的都有人用。②已經匯入的對話、筆記照樣看得到，舊對話裡的互動畫面事件不會讓對話打不開；資料庫的遷移檔都沒動。③MCP 的互動畫面、Firefox／Safari 控制留著。④升級前一天內從舊版匯入、還沒按「安裝」的技能，畫面上沒有入口了。</p>
<p><b>舊版對照</b>：這台沒有舊版；用刪之前的程式匯入一份做出來的舊資料夾，再用新版打開確認。</p>
<p><b>驗證</b>：修的錯都有先失敗後通過的測試：換後備模型時先收起舊結果、換成能讀比較少的模型時照它的長度寫摘要、工作流收尾那一瞬間按的「繼續」「停止」不再弄丟（INV-flow-1；原本時好時壞的測試，修之前 8 次壞 1 次，修之後 16 次全過）、手機的工作流搜尋欄不消失。</p>
<p>五批合在一起跑過一次：Rust 3,557 個、網頁 2,126 個測試全過；行覆蓋率後端合計 95.5%（最低 stream 89.4%）、網頁 96.0%，都過門檻；文件連結、doctest、沒用到的依賴、每條 FR 對到測試都過。全套 e2e 293 個有 280 個過；沒過的 13 個裡，3 個是測試自己的問題（長度條的字改了、假服務把 /btw 當成取標題、推播測試把這台掃連接埠的請求也算進去），改好後重跑都過，其餘 10 個的問題寫給真模型，這台只有假的替身。</p>
<p><b>沒驗證</b>：真 husky、真桌面、真遠端手腳（這台沒有）。</p>

## 待搬：遠端螢幕打開就有畫面（12-22，第一批，共三批）

<p><b>來源</b>：使用者 12-22：「遠端螢幕會怪怪的…他有時候都不會顯示」「越快速，接近原生的方法更好，不要有 lag 感」；問卷選三批都做，先修不顯示。</p>
<p><b>改了</b>：<code>crates/stream</code>（<code>feed.rs</code>、<code>streams.rs</code>、新的 <code>pace.rs</code>）、<code>crates/screen</code>（<code>prepared.rs</code>、<code>native.rs</code>、<code>x11/shot.rs</code>、<code>wlr_shot.rs</code>）、<code>crates/server/src/api/screen/</code>（新的 <code>video.rs</code>）、<code>web/src/lib/screenVideo/</code>、<code>features/live/ScreenPane.tsx</code>。</p>
<p><b>決定</b>：①先走 WebRTC，1.5 秒不通就走網頁同一個埠（WebSocket＋Media Source），不用設定；用 Media Source 不用 WebCodecs，因為 http 沒有 WebCodecs，而且量起來沒有比較慢。②抓不到畫面就不送，不再每秒重送舊的一張。③桌面重開、比 AnyBot 晚啟動、改解析度都自己跟上。④Wayland 抓圖最多等 0.7 秒；螢幕關掉時，打開畫面或按一下會叫醒它，頁面開著不動不會。⑤用網域打開時也公布這台的區網和 Tailscale 位址。⑥<code>rustix</code> 多開 <code>event</code>（等 Wayland 要有時限），<code>stream</code> 的測試加 <code>proptest</code>。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：真的 X11（Xvfb）、真的 Wayland（headless Sway）和真的 Chrome。只有網頁埠通時：以前一直是空白，現在 1.7 秒有畫面。桌面結束後 1～4 秒標「重新連線中」，桌面回來後 3.3 秒接上（一次），改解析度也跟上。螢幕關掉（Sway）：標明關掉了，按一下就亮；關著時打開頁面會自己叫醒（時間沒量）。1080p 點擊到畫面反應（25 次的中位數／p90）：WebRTC 105／137 毫秒（改之前 99～108／132～135，量不出差別），走網頁同一個埠 87～96／105～110 毫秒。</p>
<p><b>沒驗證</b>：真的遠端手腳、Mac、Safari、Firefox、GNOME／KDE、真的顯示卡和螢幕。</p>

## 待搬：遠端螢幕變快、變清楚（12-22，第二批，共三批）

<p><b>來源</b>：使用者 12-22：「越快速，接近原生的方法更好，不要有 lag 感」；三批的第二批。</p>
<p><b>改了</b>：<code>crates/stream</code>（<code>yuv.rs</code>、<code>encoder.rs</code>、<code>feed.rs</code>、<code>session.rs</code>、新的 <code>rate.rs</code>）、<code>crates/screen</code>（<code>x11/shot.rs</code>、新的 <code>x11/shm.rs</code>、<code>native/live.rs</code>、<code>wlr_shot.rs</code>、<code>mac_shot.rs</code>）、<code>crates/server</code>（<code>video.rs</code>、<code>api/screen/video.rs</code>）。</p>
<p><b>決定</b>：①X11 用 DAMAGE 知道畫面有沒有變、用共用記憶體（MIT-SHM）拿圖，沒變就不抓不送；不能共用就退回原本的抓法。②一格直接從桌面的原圖縮成 I420，不再先轉 RGB。③畫質分六級（1920 寬 60 張到 960 寬 15 張），依線路自己升降，沒有設定要選（INV-live-8）。④叫瀏覽器收到就畫（playout-delay 0），原本偶爾會壓著 200～400 毫秒。⑤遠端手腳只看手腳到主機那一段的速度。⑥抓圖和壓縮沒有分兩條線做：量起來已經達到目標。⑦<code>x11rb</code> 多開 <code>damage</code>、<code>shm</code>，是上面①要用的。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：點擊到畫面反應的中位數／p90 毫秒和每秒張數，改之前（第一批）→ 改之後，結論是變快：</p>
<ul>
<li>1080p 靜止 69／115 → 33／37；捲動文字 89／104、28.9 張 → 43／47、58.3 張；影片 93／109 → 37／42。</li>
<li>1440p 靜止 82／119 → 36／40；捲動 104／146、20.9 張 → 50／61、42.0 張；影片 117／133 → 45／58。</li>
<li>4K 靜止 141／173 → 38／51；捲動 210／323、10.0 張 → 48／55、45.8 張；影片 174／230 → 47／79。</li>
<li>主機 CPU（100% 是一核）：1080p 靜止 21% → 7%，捲動 98% → 103%；4K 捲動 72% → 120%（張數是 4.6 倍）。</li>
<li>網路突然剩 1 Mbit/s：2～3 秒內降到 960 寬，點擊反應 30～180 毫秒，恢復後逐級升回。</li>
</ul>
<p>量法限制：每格約 25 次點擊、一次；同一台上的 Xvfb 和 headless Chrome（8 核、沒有顯示卡），不含真的網路來回時間。</p>
<p><b>沒驗證</b>：真的遠端手腳、Mac（這台不能編譯那幾個檔）、Safari、Firefox、真的顯示卡。GNOME／KDE 的 Wayland 桌面沒有快速抓圖的方法，還是用截圖，會比較慢。</p>

## 待搬：遠端螢幕操作像本機（12-22，第三批，共三批）

<p><b>來源</b>：使用者 12-22：「讓我好用一點」「接近原生的方法更好，不要有 lag 感」；三批的第三批。</p>
<p><b>改了</b>：<code>crates/screen</code>（新的 <code>person.rs</code>、<code>wlr/live.rs</code>、<code>native_act/driver.rs</code>；<code>input.rs</code>、<code>backend.rs</code>、<code>keys.rs</code>、<code>x11/wheel.rs</code>、<code>portal.rs</code>、<code>mac_input.rs</code>）、<code>crates/machine</code>（新的 <code>inputs.rs</code>）、<code>crates/server</code>（新的 <code>api/screen/input.rs</code>）、<code>web</code>（<code>liveInput.ts</code>、新的 <code>liveHeld.ts</code>、<code>useFullscreen.ts</code>、<code>features/live/</code>）。</p>
<p><b>決定</b>：①按住就真的按住，重複由那個桌面做；放開靠網頁一直說「還按著哪些」，沒說到就放（INV-live-9）。②有字的鍵還是一下一下送：真的按住會被那邊的輸入法吃掉。③滾輪一格對一格；觸控板照像素走，X11 只有整格所以累積到一格才轉。④滑鼠移動不再限制 30 毫秒一次。⑤<b>滑鼠移動沒有改走 WebRTC</b>（跟計畫不同）：來回 40 毫秒、掉 1% 封包時只有 1.1% 的時間落後超過 80 毫秒，掉 3% 時 3.5%，沒有掉包就是 0，不值得多一條會亂序的路。⑥在畫面上按 Esc 是給遠端的，不再關掉抽屜。⑦全螢幕按鈕：http 也能用；https 時 Esc、Alt+Tab、Win 鍵也會送過去。⑧畫面不會高過視窗，不用捲。⑨<code>anybot-screen</code> 的測試多開 tokio 的 <code>test-util</code>：放開的時間用暫停的時鐘測，不用真的等。</p>
<p><b>順便修的錯</b>：遠端手腳上每個操作各自做，慢的會被後面的超過，「放開」可能比「按下」先到；測試 <code>a_slow_input_is_done_before_the_ones_after_it</code> 修之前失敗、修之後通過。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：真的 Chrome 對真的 X11（Xvfb）：方向鍵按住 1.2～1.5 秒自己重複、放開就停；滾輪 1、4、左右、Ctrl＋滾輪、中鍵、Alt+Tab、全螢幕裡的 Esc 和 Win 鍵都到；中文和 @ 打得進去。真的 Sway：同樣的項目，觸控板 200 像素捲 240 像素（X11 和 Sway 的一格是 120）。遠端滑鼠落後（中位數／p90 毫秒，每秒移動 60 次、1200 次、各量兩次結果一樣）：18／32、每秒到 30 次 → 9／16、每秒到 60 次，變快。量法限制：同一台上的 Xvfb 和 headless Chrome，不含網路。</p>
<p><b>整批檢查</b>：<code>make check</code> 全過（Rust 3634、網頁 2150）。e2e 不需要 husky 的 83 個檔：209 過、7 失敗：4 個是這台沒有 husky；手機的寬抽屜因為這次藏了「放大」，規格已改、重跑通過；<code>gateui</code> 重跑通過；<code>screen.spec.ts</code> 在第二批之前的程式上一樣失敗，沒有修。另外 25 個檔要 husky，沒跑；真桌面評測和覆蓋率也沒跑。工作流有幾條測試在機器忙時會讀太早而失敗，改成等到真的寫好（24 個同時跑，修之前 288 次裡 77 次失敗）。</p>
<p><b>沒驗證</b>：真的遠端手腳、Mac（這台不能編譯那幾個檔）、Windows、GNOME／KDE、Safari、Firefox、真的觸控板、手機。</p>

## 待搬：對話長度到 149% 還沒整理（12-23）

<p><b>來源</b>：使用者 12-23 附截圖「長度 149%」：「這裡有Bug 是不是不能整理？」</p>
<p><b>原因</b>：長度有兩種算法。畫面上的長度條用「服務實際數到的 token」校正估算（最多 3 倍）；每一輪開始時決定要不要整理的那邊卻從沒校正的估算開始，要這一輪問過一次模型才學到。每輪只問一次的聊天永遠學不到，所以條上 149%、程式以為還不到 50%。</p>
<p><b>改了</b>：<code>crates/agent/src/looping/estimate.rs</code>（新，從 <code>context.rs</code>、<code>control.rs</code> 搬來）、<code>looping/context.rs</code>、<code>turn/rebuild.rs</code>、<code>turn/context.rs</code>、<code>turn/call.rs</code>、<code>control.rs</code>、<code>docs/INVARIANTS.md</code>（INV-ctx-10）。</p>
<p><b>決定</b>：①兩邊都從紀錄學（同一個模型的優先），換後備模型時重新學。②長度條看的模型改成下一輪真的會用的那個（跳過正在休息的）。③對話滿了但則數很少時，留 2 則（再不行 1 則）也要整理得動；按「整理對話」後還是滿，就把留下來的長工具結果也收成一行（用 read_result 讀得回）。④摘要寫不成時，長度在這個模型讀過的 1.25 倍以內就照送，太長由服務自己說；不然修好①之後，本來還能聊的對話會變成停住。⑤服務回報的數字不到估算三成的不採用（多半是漏報快取那一段）。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>a_chat_the_service_counts_as_long_is_summarised_before_it_is_over_full</code>、<code>a_few_very_long_messages_are_summed_up_too</code> 修之前「2 failed」（no summary was asked for），修之後通過；<code>cargo test -p anybot-agent</code> 全過。</p>
<p><b>沒驗證</b>：使用者那一段對話本身（這台沒有他的資料），真的模型沒跑（這台連不到 husky）。</p>

## 待搬：左欄和「現在」照示意圖改（12-23）

<p><b>來源</b>：使用者 12-23：「UIUX 好像跟你前面畫得不太一樣，我是只說左右那兩次」。</p>
<p><b>改了</b>：<code>web/src/ui</code>（<code>Section</code> 的 list／attention、新的 <code>DecideRow</code>、<code>Working</code>，<code>ListRow</code>、<code>Select</code>、<code>SearchField</code>、<code>promptBox.css</code>）、<code>features/now</code>、<code>features/chat</code>（新的 <code>approvalParts.tsx</code>、<code>WaitingRow.tsx</code>）、<code>features/shell</code>（新的 <code>BotHead</code>、<code>FoldButton</code>、<code>railTouch.css</code>）、<code>lib/readMarks.ts</code>、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①「現在」頁的核准不再用對話裡那張大卡，改成一列；指令、會動到的檔案、可疑網址的警告仍直接看得到。②進度沒有真的數字，用會動的細條，不照圖畫百分比。③示意圖沒有「你」選單，縮成管理右邊的小圓鈕，不拿掉。④平板用手指，釘選一排兩個，<code>⋯</code> 才不會蓋住頭像。</p>
<p><b>順便修的錯</b>：看過沒做完的對話後，左欄還一直寫「沒做完」，要等別的事發生才更新。測試 <code>what this device has just read is asked for again</code> 修之前失敗、修之後通過。</p>
<p><b>驗證</b>：<code>vitest</code> 全過；<code>neverMiss</code>、<code>nowHome</code>、<code>railmenu</code>、<code>expand</code>、<code>gate</code>、<code>notify</code>、<code>pwa</code>、<code>update</code>、<code>pages</code> 的 e2e 通過；1440×900、1440×720、390×844、平板、深色都截圖和示意圖並排看過。</p>
<p><b>沒驗證</b>：<code>rail</code>、<code>fixes</code>、<code>threads</code> 的 e2e 要 husky，這台連不到（規格已照新版面改）；Safari、真的手機。</p>

## 待搬：更符合人性、聊天互動更豐富（12-24）

<p><b>來源</b>：使用者 12-24：「UI UX 做得更好更符合人性使用」「聊天視窗裡面的互動要更豐富一點，可以主動使用的，但是要兼顧 token 效率，不要送太多」。</p>
<p><b>改了</b>：<code>crates/tools/src/toolbox.rs</code>（<code>switched_off</code>）、<code>crates/agent</code>（<code>words.rs</code>、<code>prompt.rs</code>、<code>turn/start.rs</code>）、網頁的 <code>nextSteps.ts</code>、<code>ui/SendChips</code>、<code>TickedSend</code>、<code>AbilityCards</code>、<code>lib/toolName.ts</code>、<code>lib/skillTitle.ts</code>、<code>lastBot.ts</code>、空頁的字；<code>docs/UI.md</code>、<code>INVARIANTS.md</code>（INV-ability-1）。</p>
<p><b>決定</b>：①「下一步」是文末一個 <code>next</code> 區塊，一行一句，最多三顆按鈕，只在最後一則；不做成工具（工具每輪都要帶說明）。②勾選清單的「送出勾選的」全在網頁做，不花 token。③說明用的字從「顯示方式」裡刪掉重複的補回來，提示詞上限沒有調高。④「沒打開的能力」只有關著時才放進提示詞，全開的 Bot 一個字都不多；管理 AnyBot 不列，Bot 不該主動要這個權限。⑤等級的白話說明只在「照規則」時顯示，其他模式下「會先問你」不是真的。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>friendly.spec.ts</code>（桌面、手機）：按下一步會送出、勾選的送回去、關著檔案權限時給連結並捲到那一格、打開後就做得到。順手修：手機剛打開時電腦版的搜尋框會閃一下，把先打的字吃掉（<code>phone_list_finds_by_description</code> 修之前 5 次壞 2 次，修之後 10 次全過）。</p>
<p><b>沒驗證</b>：真的模型（這台沒有 husky）會不會在對的時候寫下一步、會不會照著給連結；<code>neverMiss.spec.ts</code> 的「沒做完」那一項在 main 上也時好時壞（3 次壞 2 次），沒動它。</p>

## 待搬：回答圖文並茂（12-24）

<p><b>來源</b>：使用者 12-24：「我指的聊天互動是像是，圖表呀，問問題ai會幫我做成圖文並茂，人類更好理解的樣子，圖片，圖表表格等東西那個意思」「或好看的排版更圖形化的」。</p>
<p><b>改了</b>：<code>web/src/ui/markdown</code>（<code>diagram/chartDress.ts</code>、<code>chartOption.ts</code>、<code>tokens.ts</code>、<code>Frame.tsx</code>、<code>FlowChart.tsx</code>、<code>flowLayout.ts</code>、<code>tableData.ts</code>、<code>Image.tsx</code>、<code>widget/</code>）、<code>crates/browser</code>（<code>html/pictures.rs</code>、<code>fetch/picture.rs</code>）、<code>crates/store</code>（<code>web_pictures.rs</code>、遷移 0089）、<code>crates/server/src/api/pictures.rs</code>。</p>
<p><b>決定</b>：①Bot 原本就會畫圖（提示詞已經要求），缺的是好看和網路圖片；好看由網頁做，固定提示詞一個字都沒加。②圖片用代號，不用網址：比較短，而且 Bot 編不出來（INV-pic-1）。③讀網頁有圖時才多幾行，最多四張。④主機去拿圖、瀏覽器快取一週，不存在主機；原網站刪掉後只剩說明文字。⑤手腳上的瀏覽器不列圖（它的資料庫不是聊天看的那一份）。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/figures.spec.ts</code>（真的讀 nodejs.org、圖片直接顯示，桌面淺色、手機深色各一張截圖）、<code>rich</code>、<code>widget</code>、<code>friendly</code> 的 e2e 通過；圖片的單元測試含轉址到內部位址、SVG、太大都不給。</p>
<p><b>沒驗證</b>：真的模型會不會挑對圖、放對位置（這台沒有 husky）；<code>make check-all</code>。</p>

## 待搬：圖文回答合併後檢查，修七個顯示問題（12-24）

<p><b>來源</b>：使用者 12-24：「手邊沒電腦，你都幫我檢查ok先放上去了」。</p>
<p><b>改了</b>：<code>web/src/ui/markdown</code>（<code>diagram/chartDress.ts</code>、<code>chartOption.ts</code>、<code>tokens.ts</code>、<code>flowLayout.ts</code>、<code>FlowChart.tsx</code>、<code>Table.tsx</code>、<code>rich.css</code>）。</p>
<p><b>決定</b>：①深色的雷達圖和儀表用主題的字色；儀表改成一條進度弧加數字。②往回走的線從節點側邊進出，不穿過節點。③座標數字會重疊就跳著顯示。④表格的數字不拆行，長說明欄至少 12 個字寬。⑤圖的副標題跟標題一起放在卡片上方。⑥圓餅圖百分比最多一位小數。⑦超過六項時，後面的顏色用淺一階，不重複。另外 31 個點以內的圖不放縮放條。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：新測試在修之前失敗、修之後通過；十種圖在桌面淺色和手機深色各看過一次截圖。表格不拆行和座標不重疊只在截圖上看過。</p>
<p><b>沒驗證</b>：真的模型。</p>

## 待搬：工作流的觸發加「網頁有變化」（12-24）

<p><b>來源</b>：使用者 12-23：「看看grok bot 有什麼功能是我沒有的我想坐上去」；從差異清單選「三項都做，照順序」，這是第 1 項。後面是一鍵連接 App、示範一次就學會。</p>
<p><b>改了</b>：<code>crates/flows</code>（新 <code>watching.rs</code>、<code>graph/watch.rs</code>、<code>timer/watch.rs</code>、<code>tool/trigger.rs</code>）、<code>crates/store</code>（遷移 0087、<code>flows/watches.rs</code>）、<code>crates/browser/src/fetch/plain.rs</code>（新）、<code>crates/server</code>（<code>api/flow_watch.rs</code>、<code>flow_hands.rs</code>）、<code>web/src/features/flows/WatchFields.tsx</code>（新）、<code>lib/api/flowWatch.ts</code>（新）、INV-watch-1～3。</p>
<p><b>決定</b>：①做成觸發卡片的第四種，沿用同一個定時器和引擎，不另外開頁面。②沒有變化完全不問模型。③順序、日期、「幾分鐘前」不算變化；可以填字，只比對含那些字的行和下一行。④只用一般的 HTTP 讀，不開瀏覽器、不帶登入，只看公開位址：要登入、靠程式才有內容、擋程式的頁盯不了，按「現在看一次」會說原因。⑤最快 15 分鐘看一次。⑥連續三次以上、超過六小時讀不到就暫停並說原因，改網址會自己接著盯。⑦Bot 也能用 workflow 工具設，設之前過權限閘。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：flows、browser、store、server 相關測試和 vitest 過；<code>e2e/watch.spec.ts</code> 用真的 Chromium 盯真的公開網頁（nodejs.org），看得到內容、第一次只記住、沒有執行；它抓到「剛打完字就按現在看一次沒反應」，已修並補測試。</p>
<p><b>沒驗證</b>：真的網頁變化後由真的模型接著做（這台連不到 husky；用假的內容測過）、<code>make check-all</code>。</p>

## 待搬：一年份資料、4 個請求同時進來也要快（12-24）

<p><b>來源</b>：使用者 12-24 同意三條目標：①每個套件和網頁的行覆蓋率都 ≥ 95%；②以一年份資料、4 個請求同時進來為準，95% 的一般請求小於 200 毫秒；③耗時的工作 200 毫秒內先回「已開始」並顯示進度。這一段是②和③。</p>
<p><b>改了</b>：<code>crates/store</code>（新的 <code>tasks/find.rs</code>；<code>db/writer.rs</code>、<code>threads/list.rs</code>、<code>memory/query.rs</code>、<code>tasks/perf_tests.rs</code>）、<code>crates/agent/src/control.rs</code>、<code>crates/server</code>（新的 <code>chores.rs</code>；<code>api/runtime.rs</code>、<code>api/storage/backups.rs</code>、<code>api/memory.rs</code>）、<code>web/src/features/manage/system</code>。</p>
<p><b>決定</b>：①讀取連線用 <code>mmap</code>：加大快取沒有用，因為每次寫入快取就整個作廢。代價是讀檔時硬碟真的壞掉，程式會直接結束，而不是回錯誤（INV-db-1）。②活動搜尋從最新的事件找起，湊滿一頁就停；兩個字的詞改用索引裡「用這兩個字開頭的片段」找。③「立即備份」「檢查資料庫」回 202，網頁自己問做完沒。④匯出 1,000 件任務和下載備份是產生檔案，不算一般請求。</p>
<p><b>驗證</b>：25,000 件任務、62 萬筆事件、4 核心雲端主機，正式版、同一份資料、同一支腳本，4 個請求同時讀加上一直有人寫，p95 毫秒，修改前 → 修改後：Bot 清單 576 → 10、搜尋很常見的詞 3111 → 24、搜尋找不到的兩個字 1502 → 25、記憶清單 314 → 49、記憶搜尋 319 → 79、打開最長的對話 301 → 139，結論是變快。立即備份、檢查資料庫 0.6 毫秒就回（背後各做 10.9、5.4 秒，期間其他請求最多 34 毫秒）。限制：假資料、每項只量 1 秒多、沒有真的模型。可重跑：<code>cargo test --release -p anybot-store -- --ignored --nocapture a_year_of</code>。</p>
<p><b>沒驗證</b>：依意思搜尋記憶（這台下載不到模型）、真的資料、Mac、<code>make check-all</code>。</p>

## 待搬：每個套件的測試覆蓋率都到 95%（12-24）

<p><b>來源</b>：使用者 12-24 同意的三條目標的第①條：每個套件和網頁的行覆蓋率都 ≥ 95%。</p>
<p><b>改了</b>：<code>crates/app</code>、<code>browser</code>、<code>embed</code>、<code>flows</code>、<code>machine</code>、<code>server</code>、<code>stream</code> 的測試；門檻從 85 改成 95（<code>scripts/check-coverage.mjs</code>、<code>scripts/coverage-floor.json</code>、<code>scripts/coverage.sh</code>、<code>Makefile</code>、<code>AGENTS.md</code> 第五節）。補測試時找到並修好：①手腳斷線後，正在看它畫面的人停在最後一張（<code>crates/machine/src/hub.rs</code>，INV-live-2）；②瀏覽器自己關掉之後，下一步要等滿 30 秒才知道（<code>crates/browser/src/cdp.rs</code>，INV-br-1）；③合併後固定提示詞超過預算 1 個 token（<code>crates/flows/src/tool_words.rs</code>）。</p>
<p><b>決定</b>：①沒有放寬「不算」的檔案清單，也沒有加忽略。②<code>stream</code> 的測試多用 <code>anybot-store</code>、<code>anybot-update</code> 的測試輔助（只在 dev-dependencies）：要假的下載伺服器和暫存資料夾。③手腳那一端在主機的測試裡用同一套協定假扮（<code>crates/server/src/test_support/hand.rs</code>），不起真的第二台。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：整個專案量一次（修改前 → 修改後，行覆蓋率）：app 90.0 → 95.8、stream 91.3 → 95.5、machine 91.7 → 96.0、browser 92.0 → 95.6、server 93.7 → 95.5、embed 94.2 → 97.9、flows 94.3 → 96.8；沒補的裡面最低是 sandbox 95.2、memory 95.2；網頁 95.9。</p>
<p><b>限制</b>：這台雲端主機沒有 IPv6，<code>stream/src/session.rs</code> 走 IPv6 的約 20 行量不到，在有 IPv6 的電腦上會再高一點。</p>

## 待搬：用量頁漏算的模型用量（12-24）

<p><b>來源</b>：使用者 12-24：「把你建議的討論串也都做一次」；PR 58 列出的四項漏算。</p>
<p><b>改了</b>：<code>crates/agent</code>（新的 <code>meter.rs</code>；<code>title.rs</code>、<code>ask.rs</code>、<code>control.rs</code>、<code>looping/context.rs</code>、<code>turn/context.rs</code>、<code>turn/pause.rs</code>、<code>turn/verify.rs</code>、<code>turn/verify_look.rs</code>）、<code>crates/store/src/threads/now.rs</code>、<code>docs/INVARIANTS.md</code>（INV-usage-4）。</p>
<p><b>決定</b>：①這幾種呼叫都走 <code>Meter::ask</code>，每次剛好寫一筆 <code>model.call</code>，失敗或答案沒用上也寫。②用量頁只加 <code>model.call</code>，所以摘要事件和回合結束裡的用量不會重複算。③自動摘要、卡住分析、驗收算進任務；標題、手動摘要只算進 Bot 和服務。④分段摘要有一段失敗時，等其他段讀完再回報失敗，才知道用了多少。⑤「現在」頁找失敗的服務時跳過帶 <code>purpose</code> 的呼叫，不會被晚到的摘要弄錯。⑥以前漏掉的補不回來：舊的事件沒有記是哪個模型。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒有對照。</p>
<p><b>驗證</b>：<code>meter::tests</code> 六個用量測試修正前全部失敗、修正後全部通過；<code>the_service_of_a_failure_is_the_one_of_the_turns_own_call</code> 同樣先失敗（8，應為 3）後通過。沒跑：<code>make check-all</code>、真的模型（這台連不到 husky）。</p>

## 待搬：安裝不用原始碼，一行或雙擊就好（12-24）

<p><b>來源</b>：使用者 12-24：「要解決部署問題，要非常簡單就可以使用，移除一般使用者對這個軟體的障礙」。</p>
<p><b>改了</b>：<code>install.sh</code>、<code>install.ps1</code>、<code>scripts/native/release.py</code>、<code>scripts/uninstall-mac.sh</code>、<code>crates/update</code>（<code>sign_tool.rs</code>、<code>fetch.rs</code>）、新的 <code>.github/workflows/release.yml</code>、<code>scripts/native/release-notes.md</code>、<code>desktop/src/links.rs</code>、<code>features/setup</code>（<code>StepModel</code>、<code>setupState</code>）、<code>docs/INSTALL.md</code>。</p>
<p><b>決定</b>：①沒有原始碼時，安裝腳本下載 GitHub Release 的現成檔案並核對 SHA-256，用的是自動更新同一份 <code>latest.json</code>。②LibreOffice、Python 等大套件不在第一次安裝時裝，之後在「管理 → 系統」裝；手腳那台沒有這一頁，所以照舊一起裝。③發佈只有手動按才會做，沒有簽章金鑰也能發佈，但自動更新會拒絕那份清單。④更新來源的預設仍是空的（不主動連外），沒改。⑤桌面程式裡開新分頁的連結以前按了沒反應，改用瀏覽器打開。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>

## 待搬：第一次發佈先不含 Windows（12-24）

<p><b>改了</b>：<code>.github/workflows/release.yml</code>（windows 那一段關掉，發佈不等它）、<code>install.ps1</code>（一開始就說還沒好，不下載也不建置）、<code>scripts/native/release-notes.md</code>、<code>docs/INSTALL.md</code>、<code>docs/INSTALL.en.md</code>、<code>AGENTS.md</code>。</p>
<p><b>決定</b>：在 GitHub 的 Windows 上第一次試裝才發現主程式不能在 Windows 編譯，之前的安裝檔沒有真的做出來過。使用者 12-24 選「先發 Mac 和 Linux」，Windows 接著另外做。</p>
<p><b>Windows 還差什麼</b>：①編譯：<code>tools</code>（<code>needs.rs</code>、<code>watchdog.rs</code>）、<code>provider/acp/wire.rs</code>、<code>files</code>（<code>jobs.rs</code>、<code>watch.rs</code>、<code>precheck.rs</code>、<code>shell/pipe.rs</code>）、<code>browser</code>（<code>sys.rs</code>、<code>launch.rs</code>）、<code>app/main.rs</code> 用了只有 Unix 有的程序群組和訊號。②安全：<code>tools/paths.rs</code> 的 <code>real_path</code> 會丟掉磁碟代號，也不認得 <code>\</code>，保護 <code>~/.ssh</code> 這類規則會對不到；檔名大小寫也要當成一樣。③<code>shell</code> 工具固定用 <code>/bin/sh</code>。④沒有釘好的 Windows 版 Chromium，「這台電腦缺什麼」的清單是空的。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：GitHub Actions 的 Release（PR 74 那次）：Linux x86_64、arm64 裝起來有回應；Windows 編譯失敗；這次的結果看 PR。</p>

## 待搬：Windows 版能裝能用（12-24）

<p><b>來源</b>：使用者 12-24 選「先發 Mac 和 Linux」，Windows 接著另外做。</p>
<p><b>改了</b>：<code>crates/core/src/sandbox.rs</code>（<code>path_text</code>、<code>slashed</code>、<code>CASE_INSENSITIVE_FS</code>）、<code>crates/tools</code>（新的 <code>paths/windows.rs</code>、<code>group.rs</code>，<code>paths.rs</code>、<code>needs.rs</code>、<code>watchdog.rs</code>）、<code>crates/files</code>（新的 <code>group.rs</code>，<code>shell.rs</code>、<code>jobs.rs</code>、<code>watch.rs</code>、<code>precheck.rs</code>、<code>words.rs</code>）、<code>crates/gate</code>、<code>crates/sandbox/src/jail.rs</code>、<code>crates/browser</code>、<code>provider/acp/wire.rs</code>、<code>server</code>（<code>installed.rs</code>）、<code>store/backup.rs</code>、<code>app/main.rs</code>；發佈流程、<code>install.ps1</code> 和說明的 Windows 段落放回來。</p>
<p><b>決定</b>：①Windows 的路徑一律解成 <code>C:/a/b</code> 再對規則，同一個檔的各種寫法都一樣（INV-path-4）。②<code>shell</code> 工具在 Windows 用內建的 PowerShell。沒有沙盒，照規則時每個指令都會問。③沒有程序群組，停止指令用 <code>taskkill /T</code>；AnyBot 自己被強制結束時，還在跑的指令不會跟著結束。④瀏覽器用電腦上的 Chrome，沒有就用 Edge。⑤外接 Agent 只認 <code>.exe</code>，npm 裝的 <code>.cmd</code> 還叫不起來。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：交叉編譯和 clippy 過；在 Wine 9 起得來，<code>/api/auth/state</code> 有回應；路徑規則的測試在 Wine 裡過。真的 Windows 看這個 PR 的試裝。</p>
<p><b>沒驗證</b>：真的 Windows 上的 shell 工具、瀏覽器、螢幕操作、外接 Agent、開機登入啟動。</p>

## 待搬：一鍵連接 App（12-24）

<p><b>來源</b>：使用者 12-23：「看看grok bot 有什麼功能是我沒有的我想坐上去」；從差異清單選「三項都做，照順序」，這是第 2 項。</p>
<p><b>改了</b>：<code>crates/mcp</code>（新 <code>sign_in.rs</code>、<code>slot/http.rs</code>）、<code>crates/store</code>（遷移 0088、新 <code>secrets/sign_in.rs</code>）、<code>crates/server</code>（新 <code>api/mcp/sign_in.rs</code>、<code>/oauth/callback</code>）、<code>web/src/features/manage/skills</code>（新 <code>AppsDialog</code>、<code>SignInDialog</code>、<code>mcpApps.ts</code>）、INV-mcp-2、INV-mcp-3。</p>
<p><b>決定</b>：①沿用原本的 MCP 連線，不另做一套整合；按「連接 App」選一個，到它的網頁登入，回來就好。②第一批只放任何程式都能自己登記的：Notion、Todoist、Jira／Confluence、Linear、Airtable、Miro、Sentry。GitHub、Google、Figma、Canva、Asana 要先向它們申請程式編號，monday 要管理員核准，這次不放。③回來的位址一律用 localhost（服務不收區網的 http 位址）；AnyBot 在別台時，把打不開的網址貼回對話框。④自己填網址的連線，遇到要登入的也會跳出同一個登入。⑤只有一個 Bot 時直接給它用，兩個以上讓人選。⑥新的直接依賴：<code>async-trait</code>（rmcp 的憑證介面是 async trait）、<code>reqwest</code>（要交給 rmcp 帶憑證的用戶端），兩個都已經在 rmcp 底下。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：mcp、store、server、core 相關測試和 vitest 過；<code>e2e/connect.spec.ts</code> 用真的 Chromium 對測試用的登入服務走完：登入、連好、憑證被收回後再要求登入。</p>
<p><b>沒驗證</b>：七個服務真的登入（這台的網路連不到，也不能用使用者的帳號）、<code>make check-all</code>。</p>

## 待搬：computer use 更好用（12-24）

<p><b>來源</b>：使用者 12-24：「computer use 的部分有沒有可以修正的地方，我要他超級好用」。</p>
<p><b>改了</b>：<code>crates/screen</code>（<code>prepared.rs</code>、<code>native</code> 的 <code>read.rs</code> 和新的 <code>windows.rs</code>、<code>gather.rs</code>、<code>keys.rs</code>、<code>batch.rs</code>、<code>wait.rs</code>、<code>typed.rs</code>、<code>table.rs</code>、<code>frame.rs</code>、<code>native_act.rs</code>、新的 <code>act/switch.rs</code>、<code>act/reach.rs</code>、<code>screen/given.rs</code>）、<code>docs/INVARIANTS.md</code>（改 INV-screen-1、5，新增 9、10）、新的真桌面情境 <code>tests/computer_eval/everyday.rs</code>。</p>
<p><b>決定</b>：①正式程式的螢幕包了一層，漏轉交「使用者正在動」和視窗清單，所以 INV-screen-6 的讓手以前只在評測裡有效；現在全部轉交。②<code>open_app</code> 不寫檔案時，先切回這個 Bot 動過的視窗，或標題就是那個字的視窗；使用者自己開的、Bot 沒動過的，只有寫標題才切過去。③用名字點捲到看不見的東西，自己捲過去再點；捲不到就說在上面還是下面，不亂點。④點擊和開程式多等約 1.2 秒才說「沒效果」；batch 的 <code>expect</code> 最多等 4 秒。⑤<code>ctrl+S</code> 就是 ctrl 加 s，要 shift 得寫出來。⑥沒有加新的動作，只多一個用法：<code>key</code> 可以用 <code>amount</code> 重複按（會送出的組合鍵一律只按一次）。固定提示詞沒有超過預算。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：虛擬桌面（Xvfb、openbox、真的 Chrome 和 cua-driver）上同一套 28 步，改前改後各跑一次：在開著的 Chrome 開網址 8.7 → 0.8 秒、切回 Chrome 9.0 → 0.6 秒、切回記事本 9.4 → 0.6 秒（以前還會多開一個空白的）；<code>ctrl+S</code>、<code>alt</code>、<code>Page Down</code>、兩行文字、慢 1.5 秒的頁面、頁面底下的按鈕由失敗變成功。限制：各量一次，在這台容器。把修正逐項拿掉時 17 條新測試會失敗，放回來全部通過。評測情境：瀏覽、滾輪、每個字元、複製貼上、開檔對話框、註冊、長按、文書、試算表、登入、購物、重複回覆都過。</p>
<p><b>沒過、沒驗證</b>：<code>files_are_made…</code>（這裡的 Nautilus 46 不說元件在哪，情境靠名字點就做不下去；使用者的電腦上要再跑一次）；<code>real_desktop_a_bot_works_on_a_desktop_of_its_own</code> 打字存檔都對，最後「數視窗」那一步在容器裡數到 0。要在使用者的電腦試的：真人動滑鼠時讓手、Mac 手腳、Wayland（GNOME／KDE／Hyprland）切視窗、husky 和 Grok 自己操作、<code>make real-desktop</code>、<code>make check-all</code>。</p>

## 待搬：示範一次，Bot 就學會（12-24）

<p><b>來源</b>：使用者 12-23：「看看grok bot 有什麼功能是我沒有的我想坐上去」；從差異清單選了「三項都做，照順序」，這是第三項。</p>
<p><b>改了</b>：<code>crates/skills</code>（新 <code>show.rs</code>、<code>words.rs</code>）、<code>crates/browser</code>（新 <code>spot.rs</code>、<code>js/spot.js</code>、<code>pool/own.rs</code>）、<code>crates/screen</code>（新 <code>lookout.rs</code>）、<code>crates/tools</code>（新 <code>spot.rs</code>）、<code>crates/server</code>（新 <code>shows.rs</code>、<code>api/show.rs</code>）、<code>web/src/features/live</code>（新 <code>LiveFoot</code>、<code>TeachDialog</code>）。</p>
<p><b>決定</b>：①不錄影，記「點了什麼、填了什麼」的文字，任何模型都能用，也看得到記了什麼；②密碼、驗證碼、認不出的欄位一律不記（INV-show-1）；③草稿走原本的技能確認卡，不另做一套；④Bot 回答完分頁就關了，所以示範時幫使用者開一個，停在 Bot 最後那一頁，交還就關（INV-show-2）；使用者自己打的網址只看規則有沒有擋，不出核准卡；⑤只在主機的畫面能示範，手腳機器的畫面不顯示這個按鈕。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：core、tools、skills、browser、screen、agent、server 相關測試和 vitest 過；<code>e2e/show.spec.ts</code> 用真的 Chromium 從示範、拿掉一步、寫成技能到存檔走一次（模型是假的，會檢查送出去的內容沒有密碼），截圖在 <code>target/screens/show/</code>。</p>
<p><b>沒驗證</b>：真的模型寫出來的技能好不好用（這台連不到 husky）、真桌面上的示範（用假螢幕測過）、<code>make check-all</code>。</p>

## 待搬：合併後補跑完整檢查，修好找到的錯（12-24）

<p><b>來源</b>：使用者 12-24：「把你建議的討論串也都做一次」；12-17 之後合併的 PR 都還沒跑過 <code>make check-all</code>。</p>
<p><b>改了</b>：<code>features/chat/useChat.ts</code>、<code>features/tips/tips.css</code>、<code>ui/mcpApp/McpAppFrame.tsx</code>；測試：<code>crates/screen/tests/screen</code>（新檔 <code>native_windows.rs</code>）、<code>left_tests.rs</code>、<code>McpAppCards.test.tsx</code>、<code>e2e/pages</code>、<code>useChat.bug.test.tsx</code>、<code>e2e/tips</code>、<code>neverMiss</code>、<code>rules</code>、<code>crates/app/tests</code>（<code>serve</code>、<code>install_sh</code>、<code>native_linux</code>）、<code>needs_here_tests.rs</code>、<code>screen_here.rs</code> 的測試。</p>
<p><b>決定</b>：①對話讀好、畫面還沒重畫的那一刻按送出，訊息會一直停在「傳送中」；現在那一刻送的也會寄出去，而且只寄一次。②手機上第一次使用的提示（z-index 50）蓋住選單和對話清單；現在它在頁面上面、在使用者打開的東西下面（8）。③6 條 Rust 測試假設「不是 root、有桌面、有人先建過資料夾」，改成不靠這些；程式沒動。④四條 e2e 太早看結果或連跳兩頁，改成等畫面真的換好（<code>pages.spec</code> 原本會卡滿 7 分鐘）。⑤外接工具的畫面一打開就說話時，那句話沒人聽到，一直停在等待；改成在畫面放上去的同一刻就開始聽。⑥重啟那條測試裡舊的 AnyBot 還在記憶體，偶爾搶先叫醒 Bot（只改測試）。⑦<code>crates/screen</code> 補測試，覆蓋率 95.8% 到 97.5%，沒降門檻、沒排除檔案。⑧「示範給 Bot 看」寫好技能後，確認卡跟著「示範中」的狀態一起收掉，約 1.5 秒內自己消失、技能存不了；現在卡片留到使用者回答為止。⑨第一次使用的提示剛好出現在手指要按的按鈕上時會搶走點擊；現在只有「知道了」收點擊，其餘穿過去。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：①的屬性測試修之前失敗（反例 <code>[true,false]</code>：少送一則）、修之後過；②的 e2e 修之前被提示擋住、修之後過；⑤的測試修之前失敗、修之後過；⑧⑨的測試也是修之前失敗、修之後過；⑥在負載下各跑 60 次，修之前失敗 2 次、修之後 0 次。其餘結果寫在 PR。</p>
<p><b>沒驗證</b>：要 husky 的 e2e 和 Rust 測試、真桌面評測、要下載嵌入模型的 <code>memory-map.spec.ts</code>（雲端連不到）。</p>

## 待搬：全面提升使用體驗，第一批（12-24）

<p><b>來源</b>：使用者 12-24：「UI 你要幫我優化 100 倍，這個非常重要，讓使用者體驗非常非常棒」。</p>
<p><b>改了</b>：<code>web/src/features</code> 的 <code>setup</code>、<code>now</code>（新增 <code>Ideas.tsx</code>、<code>RecoveryRow.tsx</code>）、<code>chat</code>（新增 <code>Waiting.tsx</code>）、<code>tasks</code>、<code>memory</code>、<code>files</code>、<code>manage/skills</code>；<code>web/src/lib/fillIn.ts</code>；<code>web/src/ui/PromptBox.tsx</code>。</p>
<p><b>決定</b>：①第一個 Bot 預設叫「小幫手」，不叫「空白」。②貼上的金鑰自動選服務；只有 <code>sk-</code> 開頭的看不出來，不動。③跟 FR-set-29 不一樣：還原金鑰可以「稍後再抄」，不算抄過，「現在」頁一直留一行提醒。④「現在」頁四段都空時給六個點子。⑤需要補內容的建議先放進輸入框。⑥等第一個字時在回答的位置顯示等待。⑦內建技能的說明另寫給人看的，原本那份是寫給模型的，沒改。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>沒驗證</b>：真的模型、使用者自己的資料（這台連不到）；<code>setup.spec.ts</code> 需要 husky，這台跑不了。</p>

## 待搬：全面提升使用體驗，第二批：長對話和管理頁（12-24）

<p><b>來源</b>：同第一批。</p>
<p><b>改了</b>：<code>web/src/features/chat</code>（新增 <code>follow.ts</code>、<code>QuestionBar.tsx</code>、<code>questions.ts</code>、<code>LongText.tsx</code>）、<code>features/schedule</code>（新增 <code>scheduleIdeas.ts</code>）、<code>features/manage</code>、<code>ui/ListRow</code>、<code>ui/FieldRow</code>、<code>ui/TileCard</code>、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①修正：第二則訊息以後，畫面停在原地，新回答在看不到的地方。原因是內容變短時瀏覽器自己把畫面往上移，程式當成人往上捲；現在只有內容沒變短的往上移才算人捲的，自己送出訊息一定回到最下面。②長回答的右上角浮出那一題和問過的清單；問題看得到時不出現。③貼上的長文字收起來。④「看過程」旁邊寫用了哪幾種工具。⑤手機的資料列、設定列能放同一行就放同一行。⑥Bot 的「進階」每項多一行白話；沒打開「發布前檢查」就不顯示「檢查規則」。⑦還沒有排程時給三個例子。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：①的 e2e（<code>to-bottom.spec.ts</code>「every new answer is in view」）修之前失敗、修之後過，另有屬性測試 <code>follow.test.ts</code>；其餘結果寫在 PR。</p>
<p><b>沒驗證</b>：要 husky 的 e2e（包含 <code>paging.spec.ts</code> 的往上載入）、使用者自己的資料、<code>make check-all</code>。</p>

## 待搬：合併後的九項優化（12-24）

<p><b>來源</b>：使用者 12-24：「順便載全部合成完之後再看看有沒有可以優化的地方」，看完清單後選「九項全做」（包含新增一道 GitHub 上的自動檢查）。</p>
<p><b>改了</b>：<code>crates/screen/src/lookout.rs</code>、<code>crates/server/src/shows.rs</code>（示範）；<code>crates/browser/src/js/common.js</code>（INV-br-2）；<code>crates/flows/src/timer/watch.rs</code>（INV-watch-3）；<code>crates/skills</code> 的 <code>index.rs</code>、<code>words.rs</code>、<code>show.rs</code>；<code>crates/browser/src/fetch/alone.rs</code>（新，INV-watch-4）；<code>crates/store/src/tidy/leftovers.rs</code>（新）；<code>web/src/i18n/index.ts</code>；<code>.github/workflows/check.yml</code>（新）；<code>AGENTS.md</code>。README 由另一條線改。</p>
<p><b>決定</b>：①示範時連續打進同一欄的字先收著，下一次看畫面確認焦點沒變才記下；變了就整段不記（INV-show-1 不變）。10 秒沒人問就不再截圖，有人用就馬上再看。②網頁欄位是不是秘密只有一條規則（<code>AB.secret</code>），加上驗證碼、只在標籤或提示字寫明的卡號、一格一字的輸入框。③盯網頁：上次那次執行被切斷就接著做，失敗就把同一個變化再說一次；連續失敗兩次照舊暫停。④示範寫技能和做完回頭看共用同一份規則，並附上同網站、同程式、同名技能的全文。⑤盯網頁只有在空白、字太少或被擋（403／429／503）時才開瀏覽器：臨時、沒登入、只留在那個網站、不連內部位址、讀完刪掉；字太少而瀏覽器這次讀不成時算「沒讀到」，不當成變化。⑥刪掉 30 天以上的工作流的盯網頁紀錄，和 30 天以上、沒有任何回答、草稿、筆記、頁面用到的網頁圖片會清掉，圖片最多一天查一次。⑦英文選了才下載。⑧GitHub 連不到 husky，只有那個工作流設 <code>E2E_NO_MODEL</code>，要 husky 的 e2e 在那裡列為略過。</p>
<p><b>自動檢查第一次跑抓到的</b>（都是慢的電腦才看得到，測試都是修之前失敗、修之後過）：①頁面先讀清單、後來才開始收事件，中間發生的事不會顯示，直到下一件；現在先開始收再讀。②盯網頁的面板如果在計時器還沒接手前讀到「沒有定時」，就不再問，「上次看」一直不出現；現在會問到有為止。③選完 @名字馬上打字會打在錯的位置。④登入 App 的對話框太晚開始聽結果。⑤一打開對話就打的字會被清掉（查下一條時看程式發現的）。另外兩條是測試自己太快，只改測試：<code>ask-bot</code> 網址換了、畫面還沒換就打字，字打進前一個對話；<code>widget</code> 篩選後區塊變矮，滑鼠點到按鈕原本的位置。⑥工作流改用 Chrome：GitHub 那台的 Chromium 猜是不能播 H.264，螢幕即時畫面出不來。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：盯網頁兩條和驗證碼一條的測試，換回舊程式會失敗、新程式通過。示範打 10 個字：改之前 4091 ms；改之後 16 個字的測試要求 3 秒內，通過（假螢幕，各量一次，變快）。第一次打開要下載的檔案（gzip）：398 KB → 358 KB（同一個方法各量一次）。盯網頁用真的 Chromium 對本機測試網站試過。</p>
<p><b>沒驗證</b>：真桌面上的示範、husky、Mac 和 Windows 上的臨時瀏覽器。</p>

## 待搬：全面提升使用體驗，第三批：左欄、右欄、手機操作電腦、圖文並茂（12-25）

<p><b>來源</b>：使用者 12-25：「最左邊的那欄是不是有一些地方看起來規劃的不夠簡潔／右邊那欄有些地方放大縮小會不見，然後電腦使用的方式手機也可以多一些按鈕互動，但是要整齊好看的，不要太多步驟才找得到的／中間…類型要越豐富越好…圖文並茂，像是車牌分析他就寫得很美，可以推廣」。</p>
<p><b>改了</b>：<code>web/src/features/shell</code>（<code>BotRow</code>、<code>BotLine</code>、css）；<code>web/src/ui/Drawer</code>、<code>sideWidth</code>；<code>web/src/features/live</code>（新增 <code>LivePad.tsx</code>、<code>useTouch.ts</code>）；<code>web/src/ui/markdown</code>（新增 <code>rehypePoints.ts</code>、<code>widget/kit/report.ts</code>，改 <code>Table</code>、<code>tableData</code>、<code>chart</code>）；<code>crates/agent/src/prompt.rs</code> 的 <code>RENDER_NOTE</code>；<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①左欄一個 Bot 一行，右邊只放狀態或時間，最後一句話移到提示；圖示和頭像對齊。②修正：右欄拉窄時「關閉」跑出畫面、1101 到 1600px 寬的視窗裡聊天上面的按鈕被右欄蓋住、矮視窗裡瀏覽器畫面被切掉。寬抽屜的預設從視窗的 60% 改成最多 60%、而且一定留給聊天 420px。③手機的按鈕全部攤開，不收選單；點法（點兩下、右鍵、拖曳）用一次就回到「點一下」。④報告零件加進互動區塊，固定提示詞仍在 822 以內（從別的字省出來）。⑤條列變卡片、表格變圖表由網頁做，不花 token。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：②的 <code>live-controls.spec.ts</code> 量每個寬度的按鈕都在；手機那條用真的 Chromium 點、打字、刪字、放大、捲動。其餘寫在 PR。</p>
<p><b>沒驗證</b>：真的手機（iPhone 的 Safari）、真的 Mac 螢幕的快捷鍵、真的模型會不會挑新的報告零件、<code>make check-all</code>。</p>

## 待搬：修正：操作遠端畫面時輸入法難切換、打不出中文、點滑鼠會丟字（12-25）

<p><b>來源</b>：使用者 12-25：「還有輸入法有點難切換 會被外面影響秋不了中文，滑鼠點發也是」。</p>
<p><b>原因</b>：①每打一個字母，AnyBot 都先把那台電腦的輸入法關掉再打，所以那邊切成中文也只出英文；單按 Shift 不會送過去，Ctrl+空白鍵常被這邊的系統拿走。②用這邊的輸入法時，正在選的字在看不到的框裡，這時點滑鼠，「按下」會跑到字的前面。</p>
<p><b>改了</b>：<code>web/src/features/live</code>（新增 <code>LiveKeys.tsx</code>、<code>KeysBy.tsx</code>）、<code>lib/liveInput.ts</code>；<code>crates/screen</code>（<code>Act::NextInputMethod</code>、<code>ime::next</code>、<code>live.rs</code>）；<code>crates/server/src/shows.rs</code>；INV-live-10。</p>
<p><b>決定</b>：①讓使用者選用哪一邊的輸入法，不自動猜：兩邊同時是中文時猜不準。②選那台時，這邊的框設成唯讀，瀏覽器就不會叫出這邊的輸入法。③「切換中／英」：Fcitx 直接叫它切；IBus 按 Super+空白鍵，讓桌面自己的列跟著變；Mac 按 Ctrl+空白鍵。④示範給 Bot 看時用那台的輸入法打的字，只記「在這裡打了字」，因為從按鍵不知道最後是什麼字。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：點滑鼠那條測試修之前失敗（先「按下」、字在後面）、修之後通過；<code>live-ime.spec.ts</code> 用真的 Chromium 和假螢幕，看實際送出去的順序。</p>
<p><b>沒驗證</b>：真的 Linux、Mac、Windows 桌面上的輸入法；Mac 和 Windows 上的 Safari、Firefox；<code>make check-all</code>。手腳要更新到這一版才有這個功能。</p>

## 待搬：寫程式模式第 1 步：開專案就能寫（12-25）

<p><b>來源</b>：使用者 12-25：「要有code mode 就是寫程式特化的版本，跟claude code 一樣好用才可以」；引擎選「先做 AnyBot 自己的引擎」。之後的步驟：看改動和退回、同時做幾件事、分身和少核准、hooks，等使用者試過這一步再做。</p>
<p><b>改了</b>：<code>crates/store</code>（遷移 0090、<code>threads/project.rs</code>）、<code>crates/tools/src/paths.rs</code>（<code>work_dir</code> 多一個對話參數）、<code>crates/gate</code>、<code>crates/files</code>、<code>crates/agent</code>（<code>project.rs</code>、<code>code_words.rs</code>）、<code>crates/server/src/api/projects.rs</code>（新）、<code>web/src/features/code/</code>（新）、<code>lib/newThread.ts</code>（取代 <code>startThread</code>）、聊天頁首和空對話、INV-work-1、INV-work-2（新）、INV-acp-2、INV-rule-1。</p>
<p><b>決定</b>：①不另做一種「寫程式的 Bot」：同一段對話多記一個資料夾，權限閘、工具、沙盒、外接 Agent 都問同一個函式。②沒有專案表：專案就是還在的對話指到的資料夾，最後一段刪掉就不在清單。③專案說明檔每一輪重讀 <code>AGENTS.md</code>、<code>CLAUDE.md</code>（整行 <code>@路徑</code> 會帶進來，只限專案裡，最多 40,000 字），改了不用重開。④整個家目錄、根目錄、AnyBot 自己的資料夾不能當專案。⑤開專案時可以勾「直接改檔案、跑開發指令」，會改那個 Bot 的權限等級，畫面上寫明。⑥附件放在專案的 <code>.anybot/inbox/</code>，並寫好 <code>.gitignore</code>，不會混進使用者的 commit。</p>
<p><b>順便修的錯</b>：改完程式後跑過測試，仍被要求再確認兩次；回答裡的「測試通過」被改字成「測試透過」。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：兩個錯的測試修之前失敗、修之後通過；<code>e2e/code.spec.ts</code> 過：選資料夾、開對話、Bot 讀到兩份說明檔、把 <code>a - b</code> 改成 <code>a + b</code>、跑 <code>npm test</code>，中間沒有問核准，下一段對話留在同一個專案（模型是假的，工具是真的）。</p>
<p><b>限制</b>：<code>node x.js</code>、<code>python x.py</code> 這類直接叫直譯器的指令仍會問核准（原本就刻意不放進允許清單）；外接 Agent 自己也會讀專案說明檔，會讀到兩次。「測試通過」的修正和「寫程式」畫面在同一個 commit 裡（第一次 commit 因為測試寫在同一個檔案裡被擋，檔案留在暫存區，跟著下一個一起進去），之後把測試搬到 <code>chinese/tests.rs</code>。過程中用過一次只清暫存區的 <code>git reset</code>，沒有動到 commit 和歷史，之後改用 <code>git restore --staged</code>。</p>
<p><b>沒驗證</b>：真的模型（這台連不到 husky）、真的手機、Mac、<code>make check-all</code>。</p>

## 待搬：寫程式模式第 2 步：看得到改動、退得回去（12-25）

<p><b>來源</b>：使用者 12-25：「就按照你規劃」。</p>
<p><b>改了</b>：<code>crates/files/src/keep.rs</code> 和 <code>keep/</code>（新）、<code>crates/tools/src/curate.rs</code>（多一個「一輪要開始了」）、<code>crates/agent</code>（一輪開始前通知、<code>prompt/rewound.rs</code>）、<code>crates/server/src/api/changes.rs</code>（新）、事件 <code>project.kept</code>／<code>project.restored</code>、<code>web/src/features/chat/changes/</code>（新）、<code>lib/threadProject.ts</code>（新）、INV-work-3、INV-work-4、<code>docs/UI.md</code>、<code>docs/ARCHITECTURE.md</code>。</p>
<p><b>決定</b>：①快照用系統的 git，存在 AnyBot 自己的資料夾，不在專案裡加任何東西。②兩輪之間變過的檔案算使用者改的：退回時預設不動，列出來讓人勾。③退回之前先存現況，10 秒內可以從提示復原。④退回只動檔案，不刪對話；下一則訊息會告訴模型檔案已經退回。⑤留言不另外存成一種東西，送出後就是一則普通訊息。⑥<code>files</code> 測試加 <code>proptest</code>：任意順序的 Bot 改動和使用者改動，退回後 Bot 的檔案要原樣、使用者的不動。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/changes.spec.ts</code> 過：修好總價、看改動、在第 3 行留言、Bot 照留言再改、退回、復原、自己改過 README 後再退回（README 沒動），1440×900 和 390×844 都沒有橫向捲動（模型是假的，工具和 git 是真的）。</p>
<p><b>限制</b>：同一個專案裡別的對話改的，也算「你自己改過」；被 <code>.gitignore</code> 排除的、超過 20 MB 的檔案不記也不退；這台電腦要有 git；一輪做到一半插的話不能當退回點；「改動」也列出使用者自己在這段期間改的。</p>
<p><b>沒驗證</b>：真的模型（這台連不到 husky）、真的手機、Mac、<code>make check-all</code>。</p>

## 待搬：讓 Bot 主動跟進、在範圍內自己修錯（12-25）

<p><b>來源</b>：使用者 12-25：Bot 要更主動跟進，壞掉時不要停在那邊，在範圍內自己修正，而且省 token；做法由我們決定。</p>
<p><b>改了</b>：<code>crates/agent/src/follow.rs</code>（新）、<code>runner.rs</code>、<code>answer.rs</code>、<code>turn/pause.rs</code>、<code>turn/goal_end.rs</code>、<code>looping/stuck.rs</code>；<code>crates/store/src/threads/follow.rs</code>（新）；<code>crates/tools/src/follow.rs</code>（新）、<code>builtin.rs</code>；<code>crates/flows/src/timer/after.rs</code>（新，從 <code>due.rs</code> 拆出）；<code>crates/server/src/push/notify.rs</code>；<code>crates/core/src/limits.rs</code>、事件登記表；網頁只加字和一條不收起來的提示。</p>
<p><b>決定</b>：①等待只記時間，不問模型。②不加新工具、新設定、新按鈕：約時間回來用原本的 <code>wait</code>（超過 600 秒）。③模型服務連不上隔 1、5、15、60 分鐘再試，額度用完隔 1、3、5 小時，試完才通知；金鑰錯這類再試沒用的直接通知。④卡住先照自己的方法做，一輪一次，再卡住就問（原本沒人回答還會再試一次，使用者提醒不要多餘的東西後拿掉：那時已經通知了）。⑤工作流失敗交給 Bot 修，一天最多一次，照它原本的權限；真的跑成功才恢復排程。⑥群組失敗不自動再試（不知道該由誰接），只通知。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。和現有規格不一樣的地方：FR-loop-9 原本卡住就跳卡，現在先自己試；FR-sch-10 連續兩次失敗仍然暫停，但修好跑成功會自己恢復。規格頁要跟著改。</p>
<p><b>驗證</b>：新測試在 agent、store、flows、server 都過；<code>e2e/comeBack.spec.ts</code> 用會斷線的假服務，在跑起來的伺服器上等真的一分鐘，沒有人按任何東西，答案自己出來。固定提示詞在上限 6100 內。</p>
<p><b>沒驗證</b>：真的模型會不會主動用長時間的 <code>wait</code>、工作流交給真的模型修得好不好（這台連不到 husky）、<code>make check-all</code>。</p>

## 待搬：寫程式模式第 3 步：同時做好幾件（12-25）

<p><b>來源</b>：使用者 12-25：「就按照你規劃」「你可以想辦法幫我決定就好」。</p>
<p><b>改了</b>：<code>crates/files/src/repo.rs</code> 和 <code>repo/</code>（新）、<code>crates/tools/src/paths.rs</code>（<code>copied_from</code>）、<code>crates/server/src/api/repo.rs</code> 和 <code>repo/</code>（新）、<code>api/projects.rs</code>、<code>threads/manage.rs</code>、每小時清理、<code>crates/store</code>（<code>left_projects</code>）、<code>crates/agent</code>（提示詞多說一句「這是另一份」）、<code>web/src/features/chat/changes/</code>（<code>RepoBar</code>、兩個對話框）、<code>features/code/</code>、INV-work-5、INV-work-6、<code>scripts/e2e.sh</code>（測試用的假 <code>gh</code> 在 <code>web/e2e/bin</code>）。</p>
<p><b>決定</b>：①「自己的一份」是 git worktree，放在 <code>~/AnyBot/worktrees/</code>，分支叫 <code>anybot/&lt;專案&gt;-&lt;n&gt;</code>；沒有新的資料表欄位，看資料夾裡的 <code>.git</code> 就知道是不是。②從最後一次 commit 開始，使用者沒 commit 的修改不帶過去，畫面會說。③commit 只含打勾的檔案：一般資料夾預設只勾 Bot 在這段對話改的，自己的一份全勾；使用者已經暫存的其他東西不動；專案的 hook 照跑。④直接在 main 上做的，開 PR 時推到 <code>anybot/chat-&lt;對話&gt;</code>，不推 main，也不切換使用者的分支。⑤開 PR 用這台的 <code>gh</code>；沒裝或沒登入就只推分支，給開 PR 的網址並說原因。⑥只有人按了才推；Bot 自己跑 <code>git push</code> 照樣要問。⑦對話刪掉 7 天後，乾淨的那一份會收掉（不加 <code>--force</code>），分支留著。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/code-pull.spec.ts</code>：同一個專案同時修兩個 bug，得到兩個分支，各只有自己的一個 commit、一個檔案；main 和使用者的資料夾沒變（模型和 <code>gh</code> 是假的，git 是真的）。commit 的屬性測試 <code>repo/prop_tests.rs</code>。</p>
<p><b>限制</b>：origin 是 fork 時，PR 會開在 fork 自己裡面；只支援 GitHub；自己的一份裡沒有 <code>.env</code>、<code>node_modules</code> 這類 git 沒記錄的東西。</p>
<p><b>沒驗證</b>：從 GitHub 抓專案用真的 GitHub 試過；真的 <code>gh</code> 開 PR 沒試（這台的 <code>gh</code> 不能用）、真的模型、真的手機、Mac、<code>make check-all</code>。</p>

## 待搬：手機加入主畫面沒有圖示（12-25）

<p><b>來源</b>：使用者 12-25：「手機設成桌面 圖沒出來？ 是因為憑證關係嗎」。</p>
<p><b>原因</b>：圖檔和路徑正常。iPhone 在網頁之外另外下載主畫面圖示，那個下載不接受 AnyBot 自己發的憑證（Apple 論壇和別的專案都有人回報；這裡沒有 iPhone，沒有親自重現）。</p>
<p><b>改了</b>：<code>web/touchIconPlugin.ts</code>（新）、<code>vite.config.ts</code>、<code>tsconfig.json</code>、<code>public/apple-touch-icon.png</code>、<code>e2e/pwa.spec.ts</code>。</p>
<p><b>決定</b>：建置時把圖示直接寫進 <code>index.html</code>，手機不用再下載。圖示改成 128 色（80 KB 變 23 KB），因為每次打開網頁都會帶著它；原本的網址還在。</p>
<p><b>驗證</b>：新測試 <code>home_screen_icon_needs_no_download</code> 修之前失敗、修之後通過；整個 <code>pwa.spec.ts</code> 通過。</p>
<p><b>沒驗證</b>：真的 iPhone、<code>make check-all</code>。</p>

## 待搬：寫程式模式第 4 步：少問、少錯、分頭查（12-26）

<p><b>來源</b>：使用者 12-25：「就按照你規劃」「其他你有繼續做」。規劃的第 4 步「追上 Claude Code」。</p>
<p><b>改了</b>：<code>crates/sandbox</code>（關在專案裡、沒有網路的跑法 <code>no_network.rs</code>、<code>plan.rs</code> 的 <code>boxed</code>）、<code>crates/gate/src/boxed.rs</code>（新）、<code>crates/files</code>（<code>shell.rs</code>、<code>repo/lend.rs</code> 新）、<code>crates/tools</code>（<code>copies.rs</code> 新）、<code>crates/server/src/copies.rs</code>（新）、<code>crates/agent</code>（<code>delegate/helper.rs</code> 新、<code>turn/reply/types.rs</code> 新、<code>looping/context.rs</code>、<code>code_words.rs</code>、<code>projection/steps.rs</code>）、聊天的步驟列、INV-box-1～3、INV-type-1、INV-help-1、INV-help-2、INV-proj-3、INV-risk-3 補例外。</p>
<p><b>決定</b>：①少問靠沙盒，不靠猜指令安不安全：沒有規則說到的指令，關在專案裡、沒有網路地跑就不用問；連外的程式、<code>git</code>、要用密鑰的、規則說要問的照樣問；關不住的電腦照樣問。②Bot 說做完時才跑專案自己的型別檢查，有錯才花 token；一輪最多退回 3 次。③分身不是新工具：<code>ask_bot</code> 填「自己」；預設只查不改，<code>work</code> 才動手，在專案當時的樣子（含沒 commit 的）另開一份改，做完整份放回來或都不放。④分身不占 Bot 的對話名額（派它的那段正在等它，排隊會互相等死），全部加起來同時最多 4 個；做完就封存，不塞滿清單。⑤寫程式的摘要換成交接的格式，上限 1,500 改 4,000 token；讀得少的模型（不到 32,000）照舊。</p>
<p><b>順便修的錯</b>：重新載入對話後，Bot 中途說的話會混進最後的回答（逐字的事件結束後不留，切開的位置變成 0）。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/code-helpers.spec.ts</code>：派兩個分身（一個只查，硬叫指令被擋；一個加檔案，自動放回來）、故意改錯型別被檢查退回再修好、一個沒有規則的指令關著跑，全程沒有跳核准，使用者沒 commit 的檔案沒動（模型是假的，git、tsc、沙盒是真的）。<code>sandbox/tests/boxed.rs</code> 真的跑沙盒。借出再放回的屬性測試找到一個錯：同一瞬間、同樣長度的改動會漏掉（git 的索引複製時時間變了），已修，反例留在 <code>proptest-regressions</code>。重新載入那個錯的屬性測試修之前失敗、修之後通過。</p>
<p><b>限制</b>：關在專案裡只有 Linux（核心 6.2 以上）；沒管到改權限、讀規則沒擋的檔案、專案自己的 <code>.git/hooks</code>。動手的分身要專案有 git 而且 commit 過，它那份沒有 <code>node_modules</code>、<code>.env</code>。型別檢查支援 TypeScript、Rust、Go、Python（專案要自己有設定）。伺服器在分身動手時重開，它的改動會留在那一份，不會自動放回來。</p>
<p><b>沒驗證</b>：真的模型會不會在對的時候派分身、和 Claude Code 做同一題比結果（規劃裡的「試」）、Mac、真的手機、<code>make check-all</code>。</p>

## 待搬：寫程式模式第 5 步：自己檢查自己的成果（12-26）

<p><b>來源</b>：使用者 12-25：「就按照你規劃」「其他你有繼續做」。規劃的第 5 步「自動把關」。</p>
<p><b>改了</b>：<code>crates/store</code>（遷移 0091、0092、<code>threads/project.rs</code>）、<code>crates/server/src/api/projects.rs</code>、<code>api/changes.rs</code>、<code>crates/agent</code>（<code>turn/reply/work.rs</code> 新、<code>goal/mode.rs</code>、<code>turn/plan.rs</code>、<code>turn/rebuild.rs</code>）、<code>crates/files/src/keep/review.rs</code>（新）、內建技能 <code>review</code>（新）、<code>features/code/AfterDialog.tsx</code>（新）、<code>features/chat/changes/</code>、<code>ui/parts.css</code>、INV-after-1、INV-after-2、INV-review-1、INV-review-2。</p>
<p><b>決定</b>：①「改完自動跑」一個專案一行指令，不做成一串 hooks 設定；另開的一份用原專案的那一行。②跟 Bot 自己下的指令過同一道權限閘；使用者拒絕不算失敗。③沒過就退回去修，一輪最多 3 次。④改了畫面檔只提醒一次去看，看不看得到由 Bot 判斷。⑤<code>/review</code> 不帶先前的討論，免得替自己辯護；標在「改動」那一行，按「請它修」就變成留言，走原本的留言流程。⑥Bot 不能讀的檔案（<code>.env</code> 等）不出現在它讀到的改動裡。</p>
<p><b>順便修的錯</b>：直排的設定列有說明文字時，說明和輸入框中間多一大塊空白。「退回」遇到重新存過、內容沒變的檔案會整個失敗（git 只看存檔時間），退回前先重讀一次。這個錯是 GitHub 上偶發失敗的屬性測試找到的，測試修之前失敗、修之後通過，反例留在 <code>proptest-regressions</code>。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>e2e/code-review.spec.ts</code>：設 <code>npm test</code>、Bot 第一次改錯被退回、自己修好；改標題後自己開網頁看；<code>/review</code> 標出一行、按「請它修」後真的改好；全程沒有跳核准，1440×900 和 390×844 沒有橫向捲動（模型是假的，指令、瀏覽器、git 是真的）。</p>
<p><b>限制</b>：<code>/review</code> 只看得到這段對話開始以後的改動；用指令（不是改檔工具）改的檔案不會觸發自動跑；指令超過 10 分鐘就轉到背景，不等它；沒有開發伺服器的靜態網頁它看不到。</p>
<p><b>沒驗證</b>：真的模型找錯找得準不準（這台連不到 husky）、Mac、真的手機、<code>make check-all</code>。</p>

## 待搬：修正：Bot 發過一則之後就不能再發（12-26）

<p><b>來源</b>：使用者 12-26：「發文要可以幫我發，現在一直卡住不給發文」。</p>
<p><b>原因</b>：防止「同一篇回兩次」的檢查（FR-br-17）用網址認文章。發新貼文的網址每次都一樣（首頁、撰寫頁、社團、聊天室），所以第一則發出去之後，60 天內在同一頁發任何內容都被當成重複回覆擋下來。瀏覽器和螢幕兩個工具都這樣。</p>
<p><b>改了</b>：<code>crates/store/src/post_place.rs</code>（新）、<code>browser_posts.rs</code>、<code>send_words.rs</code>、<code>crates/browser/src/send.rs</code>、<code>crates/screen/src/posting.rs</code>、<code>post_words.rs</code>、INV-br-3。</p>
<p><b>決定</b>：①看得出是一篇文章的網址，照舊 60 天內只回一次。②其他頁面只擋十分鐘內一模一樣的字。③認不出來的網址當成「不是文章」：寧可少擋，不要擋住使用者交代的事。規格頁 FR-br-17 要跟著改。</p>
<p><b>.2 每個網站問一次</b>（使用者 12-26 選的）：原本按鈕寫「送出／Send」的網站，一則文會問兩次（按鈕一次、發文一次），而且第一張卡片沒有「一律允許」。現在一則只問一次，按過「一律允許」那個網站就直接發。改了 <code>crates/gate/src/extract.rs</code>、<code>crates/browser/src/act/step.rs</code>、INV-br-4。<b>限制</b>：用螢幕操作（不是內建瀏覽器）按「送出／Send」仍然每次問，那裡不一定讀得到網址。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：瀏覽器和螢幕各一個「連發兩則」的測試，修之前失敗（「這個帳號今天回過這一篇…/compose/post」），修之後通過；網址分類有屬性測試。</p>
<p><b>沒驗證</b>：真的 X、Threads、Facebook 帳號（不登入使用者的帳號）、<code>make check-all</code>。</p>

## 待搬：手機操作電腦螢幕加上鍵盤（12-26）

<p><b>來源</b>：使用者 12-26：「到螢幕那邊也要有個鍵盤」。</p>
<p><b>改了</b>：<code>web/src/features/live</code>（新的 <code>KeyBoard.tsx</code>、<code>PadButton.tsx</code>、<code>useKeyboardAway.ts</code>；<code>LiveKeys.tsx</code>、<code>LivePad.tsx</code>、<code>Shot.tsx</code>、<code>livePad.css</code>）、<code>web/src/lib/stickyMods.ts</code>（新）、INV-live-11、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①用手機自己的鍵盤，不另外畫一個：中文輸入法、語音輸入都能用。②原本的打字框（打完再按「打進去」）拿掉，打字只留一種方法。③鍵盤開著時只留手機沒有的鍵，畫面和鍵都在鍵盤上面。④Ctrl、Alt、Shift、Win 按一下，只跟下一個鍵一起按。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>LivePad.test.tsx</code>、<code>stickyMods.test.ts</code>（屬性測試）；<code>e2e/live-controls.spec.ts</code> 在 390×844 用輸入法打中文、Ctrl+A 全選再改字，畫面和鍵都在鍵盤上面、每個鍵寬 ≥44px。直的、橫的、全螢幕都截圖看過。</p>
<p><b>沒驗證</b>：真的 iPhone 和 Android（鍵盤高度是模擬的）、整個螢幕的畫面（這台下載不到編碼器，用 Bot 的瀏覽器畫面試，兩邊是同一個元件）、<code>make check-all</code>。</p>

## 待搬：修正：對話用量照模型真正的上限算（12-26）

<p><b>來源</b>：使用者 12-26 附截圖「島編 142%」：「還是沒有及時壓縮 或是可以調整大一點context 之類的？」，說明後選「跟真實的吧」。</p>
<p><b>原因</b>：模型上限是寫死的表，已經過時：Sonnet 4.6 以後官方是 100 萬，表上是 20 萬，所以 28% 顯示成 142%。外接 Agent（Claude Code）會自己回報長度和上限，但 AnyBot 沒讀，顯示的是自己紀錄的估計。</p>
<p><b>改了</b>：<code>crates/core/src/agents.rs</code>、<code>crates/agent</code>（<code>looping/settings.rs</code>、<code>control.rs</code>、<code>turn/call.rs</code>、<code>turn/context.rs</code>）、<code>crates/provider/src/acp/turn.rs</code>、<code>web/src/features/chat/ContextChip.tsx</code>、INV-ctx-11、INV-ctx-12。</p>
<p><b>決定</b>：①上限照官方文件（12-26 查的）：Claude 4.6 以後 100 萬，Grok 4.3、4.20 100 萬，Grok 4.5～4.7 50 萬，GPT-5.4 以後（mini、nano、codex 除外）105 萬；查不到的維持原樣。②開始整理和停下來整理的長度不變（Sonnet 仍是約 10 萬、17 萬），不然每則訊息會更貴更慢。③只有真的到上限的 85% 才標紅、才因為太長停下來。④外接 Agent 回報過就用它的數字，並拿掉「整理對話」按鈕，因為整理 AnyBot 的紀錄不會讓它變短。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>a_known_models_window_is_the_one_its_maker_gives</code>、<code>the_length_an_external_agent_says_is_the_one_shown</code> 等新測試。</p>
<p><b>還沒做</b>：摘要一直寫失敗時長度會一直漲（用假模型重現過，一路到 304%），等使用者決定要不要修。</p>
<p><b>沒驗證</b>：使用者「島編」那段對話本身、真的 Sonnet 和 Claude Code、<code>make check-all</code>。</p>

## 待搬：寫程式模式第 6 步：接完整的 Claude Code（12-26）

<p><b>來源</b>：使用者 12-25：「就按照你規劃」「其他你有繼續做」。規劃的第 6 步「圖片和 <code>/</code> 指令送到 Claude Code」。</p>
<p><b>改了</b>：<code>crates/provider/src/acp/</code>（<code>commands.rs</code>、<code>live.rs</code> 新、<code>prompt.rs</code>、<code>pool.rs</code>、<code>handshake.rs</code>、<code>wire.rs</code>、<code>turn.rs</code>）、<code>types.rs</code>（<code>Request::command</code>）、<code>crates/agent/src/turn/plan.rs</code>、<code>crates/server/src/api/providers/commands.rs</code>（新）、<code>web/src/features/chat/</code>（<code>slash.ts</code>、<code>useBotSkills.ts</code>、<code>SlashList.tsx</code>）、INV-acp-3。</p>
<p><b>決定</b>：①清單由外接 Agent 自己給，不寫死；選單裡標「Claude Code」，排在 AnyBot 的指令和技能後面，同名用 AnyBot 的。②第一次打 <code>/</code> 而那個資料夾還沒問過時，起一次只問清單、不送話，不花額度。③會繞過 AnyBot 權限或換登入的 26 個指令不送。④指令要原樣送才會被執行，所以那一句前面不能放指示和歷史；對話的第一句就是指令時，指示留到下一句再帶。⑤沒給它看過的舊圖片最多補最近 4 張。⑥不收圖片的外接 Agent 照舊說明圖片沒有送。</p>
<p><b>順便修的錯</b>：使用者打 <code>/plugin install …</code> 這類的話，原本會被轉接程式直接執行，不經過權限閘；現在當一般的字送。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>crates/provider/tests/acp_commands.rs</code>、指令的屬性測試、<code>turn/plan/agent_command_tests.rs</code>、<code>api/providers/tests/commands.rs</code>、<code>e2e/agent-commands.spec.ts</code>（1440×900 和 390×844）。外接 Agent 是假的；真的轉接程式（claude-agent-acp 0.113.0）只讀過原始碼。</p>
<p><b>限制</b>：外接 Agent 上次試連失敗時，選單不列它的指令。</p>
<p><b>沒驗證</b>：真的 Claude Code（花使用者的額度）、其他外接 Agent 的指令清單、<code>make check-all</code>。</p>

## 待搬：「現在」改成工作看板（12-26）

<p><b>來源</b>：使用者 12-26：「想做那種 sprint，工作可以拉左邊拉右邊」「有重複的功能都要整合，第一性原理，最簡化的流程」，看過規劃後說好。</p>
<p><b>改了</b>：<code>crates/store/src/threads/todo.rs</code>（新，INV-now-2）、<code>tasks.rs</code>、<code>crates/server/src/api/now.rs</code>（多 <code>todo</code> 和每件工作的 <code>project</code>）、<code>api/threads/manage.rs</code>（建立對話可以帶 <code>draft</code>）、事件 <code>thread.planned</code>、<code>web/src/features/now/</code>（新 <code>Board</code>、<code>Column</code>、<code>moves.ts</code>）、<code>ui/Page</code> 的 <code>board</code>、<code>ui/PromptBox</code> 的 <code>later</code>、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①一件工作就是一段對話，沒有新的資料表；「還沒做」就是草稿。②拉回去等於停下來，輸入框留一句「接著把剛才停下來的做完。」，本來有打字就留原本的。③「完成」用現有的封存。④兩個視窗同時按開始，用同一個 <code>client_id</code>，只會開工一次。⑤同時做幾件照原本的對話名額排隊，不另外設上限。</p>
<p><b>順便修的錯</b>：排隊中、還沒輪到的對話被停下來，會一直顯示「正在做」。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>work_stopped_before_its_turn_came_is_not_running</code> 修之前失敗、修之後通過；store 439 條、網頁 2,420 條過；<code>e2e/nowHome.spec.ts</code> 四條過（新的一條：放著、拖去開工、拖回來停下、做完、完成和復原、手機按開始、另一個視窗自己跟上）。</p>
<p><b>沒驗證</b>：要 husky 的 e2e（這台連不到）、真的手機、<code>make check-all</code>。</p>

## 待搬：日程依 Bot 篩選（12-26）

<p><b>來源</b>：使用者 12-26：「我的日期那邊是不是可以依照不同bot來做篩選，不然全部混再一起可能會非常混亂」。</p>
<p><b>改了</b>：<code>crates/server/src/api/schedule.rs</code>（每個排程多回 <code>bots</code>）、<code>web/src/features/schedule/</code>（<code>BotFilter.tsx</code> 新、<code>model.ts</code> 的 <code>shownFor</code>、<code>SchedulePage.tsx</code>、<code>PhoneList.tsx</code>）。</p>
<p><b>決定</b>：①一個下拉選單，日、週、月、即將執行、手機清單都跟著它。②工作流裡有好幾個 Bot 時，選其中任何一個都看得到，不只第一個。③只列有排程的 Bot；只有一個 Bot 有排程時不出現。④選了 Bot 再按「＋ 排程」，「誰」先填好那個 Bot。⑤只有一個篩選，手機直接放出來，不收進「篩選」按鈕。⑥跟任務、頁面的篩選一樣，離開這頁就回到所有 Bot。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>BotFilter.test.tsx</code>、<code>model.test.ts</code> 的屬性測試、<code>a_schedule_names_every_bot_that_takes_part_once</code>、<code>e2e/scheduleBots.spec.ts</code>（1440×900 和 390×844）。</p>
<p><b>沒驗證</b>：使用者的真資料、<code>make check-all</code>。</p>

## 待搬：修正：摘要一直寫不成時，對話長度一直往上漲（12-26）

<p><b>來源</b>：使用者 12-26：「對話的部分要修理」（接 12-26 的 142%）。</p>
<p><b>原因</b>：摘要只問正在用的那個模型，寫得太短、空白或出錯就記一句「稍後再試」，對話照樣送；每一輪都這樣，長度就一直漲（假模型 20 輪到 304%）。</p>
<p><b>改了</b>：<code>crates/agent</code>（<code>looping/context.rs</code>、<code>turn/context.rs</code>、新的 <code>turn/context/put_away.rs</code>、<code>control.rs</code>、<code>words.rs</code>）、網頁的一句提示、INV-ctx-13。</p>
<p><b>決定</b>：①先換 Bot 的其他模型寫，背景整理和「整理對話」按鈕都一樣。②連續 3 次寫不成、而且到了要停下來整理的長度，才不寫摘要直接收起較早的對話；留下之前的摘要、太短的那份、使用者最近 12 句話（每句最多 300 字），並告訴模型內容不完整、不要猜。③服務斷線造成的失敗不算次數。④原文都還在紀錄裡，畫面往上捲看得到。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>a_conversation_whose_summary_always_fails_stops_growing</code>（太短、空白、出錯三種，各 24 輪）修之前失敗、修之後通過。</p>
<p><b>沒驗證</b>：使用者「島編」那段對話、真的模型、<code>make check-all</code>。</p>

## 待搬：修正：從 GitHub Releases 安裝，依賴沒有一起裝好（12-26）

<p><b>來源</b>：使用者 12-26：「如果是直接安裝的就是去我GitHub 上面裝release 版本的也要可以都把依賴直接安裝好喔」「不然不能用」。</p>
<p><b>原因</b>：貼一行的裝法把所有依賴留到之後在畫面上按；<code>.deb</code>／<code>.rpm</code> 沒列建議套件；Mac、Windows 的安裝檔什麼都不補，Windows 連「缺 Node.js」都不會說。</p>
<p><b>改了</b>：<code>crates/server/src/needs_start.rs</code>、<code>node_here.rs</code>（新）、<code>needs_here.rs</code>、<code>api/needs.rs</code>、<code>core/src/needs.rs</code>（Windows 也要 Node.js）、<code>tools/src/needs.rs</code>、<code>provider/src/acp/startable.rs</code>、<code>app/src/main.rs</code>（<code>__anybot_node</code>）、<code>install.sh</code>、<code>scripts/native/deb.sh</code>、<code>rpm.sh</code>、<code>.github/workflows/release.yml</code>（試裝時也檢查有沒有補好）。</p>
<p><b>決定</b>：①不用密碼的由主機第一次啟動自己補，每種裝法都一樣；只有安裝好的程式會補，開發和測試的不會。②下載 Node.js 只留主機那一份，<code>install.sh</code> 原本的拿掉；版本釘死 24.24.0，不再跟著最新的。③從 release 裝時，系統套件裝不成不擋 AnyBot 本身。④<code>.deb</code> 順便加 Ubuntu 給 bwrap 的 AppArmor 規則（跟 <code>install.sh</code> 同一條，移除時刪掉），不然 Codex 的指令跑不了。⑤Claude Code、Codex、OpenCode 是別家的程式，不自動裝。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>alone_it_takes_the_published_program_with_everything_it_needs</code>、<code>a_published_program_is_installed_even_when_the_packages_are_not</code>、<code>a_too_old_node_is_left_alone_and_anybot_brings_its_own</code>、<code>one_that_runs_takes_the_place_and_one_that_does_not_leaves_what_was_there</code>；真的下載和三個平台的試裝見 PR 的自動檢查。</p>
<p><b>沒驗證</b>：真的 Mac、Windows 電腦上接著登入 Claude Code 對話、Fedora 真機、<code>make check-all</code>。</p>

## 待搬：修正：Bot 操作電腦時開的 Chrome 分頁，用完自動關掉（12-27）

<p><b>來源</b>：使用者 12-27：「使用電腦板的chrome 時非常吃記憶體 有沒有辦法他用完就把分頁關掉」。</p>
<p><b>原因</b>：有桌面的電腦上，Bot 用 <code>computer</code> 的 <code>open_app</code> 在使用者的 Chrome 開網頁，之後沒有任何程式會關它。另外遠端電腦上的 <code>browser</code> 工具靠 <code>turn.ended</code> 事件關分頁，但那台的資料庫從來沒有這個事件，所以也不關。</p>
<p><b>改了</b>：<code>crates/screen</code>（新的 <code>pages.rs</code>、<code>pages/</code>、<code>page_words.rs</code>、<code>x11/close.rs</code>，<code>act/open.rs</code>、<code>tool.rs</code> 多一個 <code>keep</code>）、<code>crates/server/src/turn_ends.rs</code>（新）、<code>crates/machine</code>（<code>TurnEnded</code>）、<code>crates/tools</code>（<code>Tool::turn_ended</code>）、<code>crates/browser/src/tool.rs</code>、INV-screen-11。</p>
<p><b>決定</b>：①Bot 的網頁開在它自己的視窗，關的時候關整個視窗，才不會誤關使用者的分頁。②一輪結束就關；同時最多 6 頁，跟 <code>browser</code> 工具的上限一樣。③要留給使用者看的，Bot 用 <code>keep</code> 留著；有沒存的內容也留著。④使用者正在操作時不搶，等他放開再關。⑤沒有新的設定或按鈕。⑥固定提示詞超過預算 20 個 token，把 <code>computer</code> 其他欄位的說明寫短，預算沒動。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：把修正拿掉，<code>pages</code> 的 7 條裡 6 條失敗、<code>turn_ends::tests</code> 2 條都失敗；放回去全部通過。真的 Chrome 159 加 cua-driver 0.53.0（Xvfb＋openbox）親手試：使用者 2 頁時 573 MB，Bot 開 5 頁後 1,006 MB，一輪結束 2～10 秒還有約 970 MB（Chrome 晚一點才放），25 秒後 568 MB；結論是變省。量法的限制：一次、每頁 60 MB 的測試網頁、PSS 加總、沒有真的網站。也試了 Chrome 剛啟動先還原舊分頁、有沒存內容的頁面、<code>keep</code>，使用者的分頁都還在。</p>
<p><b>限制</b>：使用者自己在 Bot 的那個視窗裡開的分頁會一起關；Bot 自己用快捷鍵或點連結在使用者的視窗裡多開的分頁不會關；Safari 不算在內。</p>
<p><b>沒驗證</b>：Mac（寫了，這裡沒有 Mac 可試）、Windows、Wayland、真的模型、<code>make check-all</code>。</p>

## 待搬：修正：Bot 給的選項直接寫答案或做法，不再反問（12-27）

<p><b>來源</b>：使用者 12-27：「有時候給我的選項應該要是答案要怎麼做而不是在問一次問題欸」。</p>
<p><b>原因</b>：問題卡的選項只告訴模型「可以點的選項」，回答底下的按鈕只說「使用者的話」，都沒說要寫答案，所以模型會把問題換句話再寫一次。</p>
<p><b>改了</b>：<code>crates/tools/src/words.rs</code>（<code>ask_user</code> 的說明）、<code>crates/agent/src/prompt.rs</code>（文末 <code>```next</code> 的說明），和兩邊的測試。</p>
<p><b>決定</b>：①兩處都寫明「可照做的答案，勿反問」；在等使用者選的時候，文末的按鈕也寫答案。②不用程式擋問號：選標題、選文案時，選項本來就可能是問句。③提示詞上限沒動，把 <code>ask_user</code> 其他說明縮短。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>the_model_is_told_that_choices_are_answers</code>、<code>every_prompt_asks_for_rich_visual_first_replies</code> 修之前失敗、修之後通過；兩個提示詞上限的測試通過。</p>
<p><b>沒驗證</b>：真的模型照不照做（這台連不到 husky）、<code>make check-all</code>。</p>

## 待搬：修正：Bot 操作 Chrome 時內容被截斷；有桌面的電腦上每個 Bot 也用自己的 Chrome 設定檔（12-27）

<p><b>來源</b>：使用者 12-27：「他chrome 有時候會被截斷 可以讓他用script 操控嗎？應該有啥rdp」「對cdp 操作使用 然後有mcp 的東西就讓mcp 做，只是也要兼顧觀察性」「可以自動嗎？ 我該不會每個profile 都要做一次吧」「我需要可以換profile 才可以因為我目前多個bot 共用同一台電腦」。</p>
<p><b>原因</b>：①<code>computer</code> 讀網頁時，驅動程式從頁首數到 400 個元件就停，長頁捲下去後看得到的一個都讀不到。②<code>browser</code> 讀長頁時字就佔滿一個工具結果的上限，元件清單和「後面還有」整段被切掉；過了上限也沒有辦法接著讀。③有桌面的電腦上 <code>browser</code> 被藏起來（12-12），Bot 只能看螢幕操作使用者的 Chrome。</p>
<p><b>改了</b>：<code>crates/screen/src/native/read.rs</code>；<code>crates/browser</code>（<code>read.rs</code>、<code>js/read.js</code> 的 <code>from</code>，<code>pool/profiles.rs</code> 的 <code>profiles_besides</code>，<code>tool.rs</code>、<code>words.rs</code>）；<code>crates/server/src/state.rs</code>；INV-screen-12、INV-br-5、INV-br-6。另外修好 <code>acp_commands</code> 偶爾失敗（兩個測試共用資料夾）。</p>
<p><b>決定</b>：①取代 12-12「都用桌面的就好」：有桌面時也提供 <code>browser</code>，沿用本來就有的「每個 Bot 一個設定檔」、即時畫面、登入交給使用者，不加新畫面。代價是要在 Bot 的 Chrome 另外登入一次。②先做過「接上使用者自己的 Chrome」（<code>chrome://inspect/#remote-debugging</code>），用真的 Chrome 159 試過後拿掉：每次重新連線都要按「允許」；Chrome 開著兩個設定檔時，新視窗開在使用者最後用的那個，連線中途換了也跟著換，指定另一個會被拒絕，所以沒辦法讓每個 Bot 固定用一個。③Bot 有兩個以上設定檔時，<code>open</code> 的結果會列出來，它才知道可以換；只有一個就不寫。④已接 MCP 的服務先用 MCP，寫在兩個工具的說明；提示詞上限沒動。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：拿掉修正，<code>what_shows_of_a_page_scrolled_down_a_long_way_is_read</code>、<code>a_long_page_is_never_cut_off_and_is_read_to_its_end</code>（屬性測試）、<code>a_very_long_page_is_read_to_its_end</code> 都失敗；放回去通過。屬性測試另外找到「剛好切在 emoji 中間」，一起修了。真的 Chrome（Xvfb 當桌面）加假的模型：兩個 Bot 同時開同一個網站，各自登入，互相看不到；一輪結束、瀏覽器關掉後再開，兩個都還登入著；給其中一個第二個設定檔，它看得到名字、換過去是沒登入的狀態。</p>
<p><b>限制</b>：遇到不讓程式操作的瀏覽器登入的網站，Bot 會改用 <code>computer</code> 或請使用者處理。</p>
<p><b>沒驗證</b>：Mac、Windows、真的網站登入（例如 Google）、真的模型，<code>make check-all</code>。</p>

## 待搬：修正：整理專案紀錄的同時記下專案，那一次偶爾會記不成（12-27）

<p><b>來源</b>：PR 113 的自動檢查有兩個 <code>keep::tests</code> 失敗，跟那個 PR 的改動無關。</p>
<p><b>原因</b>：每天整理一次專案紀錄（<code>git gc</code>）時，它會刪掉清空的物件資料夾；另一個 git 剛建好資料夾、還沒寫進去時被刪，那一輪就沒有紀錄，不能退回。</p>
<p><b>改了</b>：<code>crates/files/src/keep/git.rs</code>：遇到這一種錯誤就再跑一次，最多 5 次。</p>
<p><b>決定</b>：不讓整理佔住鎖，大專案整理要很久，下一輪會等它。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：<code>a_folder_that_packing_takes_away_does_not_fail_a_snapshot</code> 修之前 5 次裡失敗 4 次，修之後 5 次都過；用真的 <code>git gc</code> 同時跑也重現過同一個錯誤。</p>

## 待搬：修正：GNOME 桌面的即時畫面開著，電腦記憶體一直被吃滿；Ubuntu 的 Chromium 開不起來，Bot 互搶桌面（12-29）

<p><b>來源</b>：使用者 12-29：「這應該是個Bug 要幫我修復我的Bug 我不能一直塞滿記憶體」「改到firefox 也可以每個Bot 有自己對應的設定檔案，不要跟人家打架，然後記憶體問題也要修正，要自動可以釋放，不要塞爆電腦」。</p>
<p><b>原因</b>：①GNOME 上的即時畫面沒有快速抓圖的方法，就一直用桌面的截圖服務，最快一秒 11 張；那個服務（<code>xdg-desktop-portal-gnome</code>）每截一張就留住約 0.35 MB 不放，45 分鐘用掉 10 GB，被系統砍掉。②它被砍掉後，遠端控制的連線就沒了，但程式把「連線沒了」當成普通失敗，不會重接，之後每個點擊和按鍵都失敗。③Ubuntu 的 Chromium 是 snap，不准寫 <code>~/.local/share</code>，Bot 的設定檔放在那裡，每次一開就結束（代碼 21），所有 Bot 只好共用桌面上的同一個瀏覽器。</p>
<p><b>改了</b>：<code>crates/screen/src/portal/pictures.rs</code>（新）、<code>portal.rs</code>、<code>portal/session.rs</code>、<code>desktop.rs</code>、<code>shoot.rs</code>、<code>native.rs</code>、<code>native/live.rs</code>；<code>crates/browser/src/snap.rs</code>（新）、<code>pool/profiles.rs</code>、<code>pool/turns.rs</code>；INV-live-12（新）、INV-br-5、<code>docs/ARCHITECTURE.md</code>。</p>
<p><b>決定</b>：①即時畫面改讀遠端控制連線本來就有的影像串流，用系統的 <code>gst-launch-1.0</code> 讀：不用連結 PipeWire 函式庫，沒有它的電腦照樣能裝。10 秒沒人看就結束。②沒有 GStreamer，或版本太舊沒有 <code>on-disconnect</code>（串流斷了不會說，會把舊畫面當現在的）時，退回截圖，但最少隔 2 秒一張：會慢，也還是會慢慢長。③串流斷了、或 portal 說「Invalid session」，都算桌面不見了，用記住的允許重新接上，不再跳視窗。所以在 GNOME 按「停止分享」只會停到下一次使用；要真的停，停 Bot 或停 AnyBot。④不改用 Firefox：現在的 Firefox 是所有 Bot 共用一份設定檔，能做的動作也比較少；Chromium 本來就是每個 Bot 一份，只要放對地方。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：①真的 GNOME 50 桌面（Ubuntu，Wayland）：改之前，畫面開著時截圖服務約 26 分鐘從 44 MB 長到 2,024 MB，每張截圖約 0.35 MB；改之後的讀法跑 25 秒、看 539 次，一張截圖都沒拍，第一張 63 ms，gnome-shell 固定多 35 MB（40 秒內不再長，停掉就還，連開連關 5 次不累積）。結論：省記憶體。限制：一台、各量一次，改之後量的是讀畫面的那一段，還沒量裝好的整個程式。②砍掉截圖服務，讀的那一端 1 秒內說「斷了」，讀取程式沒有殘留。③<code>the_live_view_of_a_desktop_that_pays_for_every_screenshot_takes_few_of_them</code>：拿掉限速時 1.5 秒截 24 張（上限 4）失敗，放回去通過；<code>a_stream_that_ended_while_nobody_looked_is_gone_too</code> 修之前失敗、修之後通過。④同一台的 snap Chromium：<code>one_bots_cookie_is_not_visible_to_another_bot</code> 修之前「exit status: 21」，修之後通過；其他會自動跑的瀏覽器測試也過（其中 3 個的資料夾在 <code>~/.cache</code> 底下，snap 讀寫不到，換到一般資料夾才過）。⑤Linux 的 check-fast、螢幕測試（Linux、Mac）全過。</p>
<p><b>限制</b>：①snap Chromium 只能上傳、下載家目錄裡不是隱藏的資料夾（Bot 的 <code>~/AnyBot/…</code> 可以）。②它的設定檔不在 AnyBot 的資料夾，「儲存空間」頁沒有算進去。③GNOME 上執行中改解析度，畫面會縮放成舊的大小，要重新接上才對（點擊的位置本來就有這個問題）。④每個 Bot 的 Chromium 是全新的，要各登入一次。</p>
<p><b>沒驗證</b>：KDE、Ubuntu 24.04 的 GStreamer、真的模型操作一輪、<code>make check-all</code>。Mac 上 check-fast 過不了：<code>crates/sandbox/src/words.rs</code> 的 <code>NO_BOX</code> 在 Mac 沒用到，main 就有，這次沒動。</p>

## 待搬：修正：GNOME 上點到「停止分享螢幕」就斷線，桌面的畫面服務當掉後接不回來（12-29）

<p><b>來源</b>：使用者 12-29：「為什麼遠端這麼容易壞掉，好像又壞了」「好，幫我修好遠端斷線，裝上去重啟」。</p>
<p><b>原因</b>：①GNOME 上面那條的「停止分享螢幕」一按下去就切斷所有遠端連線。16:19 使用者在即時畫面連點三次，每次按下約 0.02 秒後就斷（點的位置沒有紀錄，是從時間和 GNOME 的程式碼推的）。②第三次重接時 <code>xdg-desktop-portal-gnome</code> 自己當掉（SEGV）。它會自己重開，但前面那層 <code>xdg-desktop-portal</code> 從此一直說 <code>AvailableDeviceTypes</code> 是 0，所以重接和「重試」都失敗，要重開那一層才行。③服務當掉後，舊的連線照收點擊、回「成功」，其實沒有按。</p>
<p><b>改了</b>：<code>crates/screen/src/portal/sharing.rs</code>（新）、<code>portal/front.rs</code>（新）、<code>portal/peer.rs</code>（新，測試用）、<code>portal.rs</code>、<code>portal/session.rs</code>、<code>atspi.rs</code>、<code>words.rs</code>；<code>crates/server/src/api/screen/input.rs</code>；網頁的錯誤文字分出 <code>errScreens.ts</code>（<code>err.ts</code> 滿 500 行）；INV-live-4、INV-live-13（新）。</p>
<p><b>決定</b>：①按鈕用無障礙的樹找，看樣子認（一個按鈕裡剛好兩個圖示、沒有字），不看名字，所以什麼語言都一樣。只有按在最上面 48 點以內才找，約 10～20 毫秒；0.4 秒內找不到就照常按。②每次動手前問一次前面那層。③只重開 <code>xdg-desktop-portal</code> 這一個服務（經 systemd 的 D-Bus），不重啟 AnyBot；一次沒用，60 秒內不再試。④正在做的那一下不自動重送，回「沒送到」，下一下就正常。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：同一台 Ubuntu（GNOME 50）另開一個看不見的獨立桌面，跑同一個測試兩次。修正開著：按「停止分享」3 次都擋下，每次約 18 毫秒，連線沒斷，旁邊照常能按；讓服務當掉 4 次（先看、先點各 2 次），每次都說「斷了」並在 0.5～0.6 秒內接回，沒有再跳允許視窗。修正關掉：按下去連線就斷；當掉後的點擊都回「成功」，沒有發現斷線。單元測試：<code>exactly_the_place_of_the_stop_sharing_button_is_it</code>、<code>a_portal_that_forgot_what_can_be_pressed_is_started_again_each_time_it_worked_in_between</code>。</p>
<p><b>限制</b>：①獨立桌面沒有 systemd，重開服務那一步是用代替的程式做的。②遠端的手腳上也會擋，但網頁顯示的是一般的「沒辦法操作」。③當掉的那一刻，正在做的那一下要重做。</p>
<p><b>沒驗證</b>：KDE、GNOME 46（Ubuntu 24.04）、<code>make check-all</code>。</p>

## 待搬：修正：GNOME（Ubuntu）上 Bot 操作 Chrome 一直壞掉：切不到視窗、中文打不進去、進錯設定檔（12-30）

<p><b>來源</b>：使用者 12-30：「他使用chrome 都會操作壞掉，幫我修一下，要很順利地切換以及轉換」。</p>
<p><b>原因</b>：①GNOME 上螢幕驅動程式的「叫到前面」每次都失敗，視窗清單沒有位置和前後順序，編號還會因為關掉別的視窗而跑掉，所以切換、關閉從來沒成功過，也會點到別人的視窗。②驅動程式在 GNOME 用不了剪貼簿，鍵盤沒有的字（中文）被桌面默默丟掉，卻回「打了字」。③每個 Bot 要自己從頭像選單切到自己的設定檔，常常按錯。④連線後的第一下按鍵和點擊程式聽不到。⑤往下捲、放大看被當成「卡住」；外接 Agent 回報一次、真的做一次，被算成兩次，而且沒先提醒就直接跳卡片等人。</p>
<p><b>改了</b>：<code>crates/screen/src/gnome.rs</code>（含 <code>gnome/</code>，新）、<code>native/gnome.rs</code>（新）、<code>portal/clip.rs</code>（新）、<code>profiles.rs</code>（新）、<code>native_act/launch.rs</code>（新，從 <code>native_act.rs</code> 拆出）、<code>native_paste.rs</code>、<code>portal.rs</code>、<code>portal/session.rs</code>、<code>atspi.rs</code>、<code>native.rs</code>、<code>pages/open.rs</code>、<code>pages/shut.rs</code>、<code>act/open.rs</code>、<code>prepared.rs</code>；<code>crates/agent/src/looping/stuck.rs</code>、<code>turn/host.rs</code>、<code>turn/batch.rs</code>；<code>crates/provider/src/acp/permission.rs</code>。INV-screen-13、14、15、INV-turn-9（新）。另外修掉三個只在 Mac 上出現的 clippy 警告（<code>sandbox</code> 兩個、<code>browser</code> 的測試一個）。</p>
<p><b>決定</b>：①視窗清單改從無障礙的樹讀：程式自己說哪個視窗是作用中，GNOME 說每個視窗在哪、誰在上面，兩邊對起來；對不出來就說不知道，不猜。②叫到前面用 GNOME 自己的切換鍵（Alt+Shift+Esc），按到對的視窗為止。③剪貼簿跟遠端控制用同一個授權，所以舊的授權要重新同意一次；按「管理 › 機器 › 重試」就會再問。④設定檔用「名字剛好等於 Bot 的名字」找，找不到就照舊。⑤同樣的動作要得到同樣的結果才算重複；看到的東西一直不同時，做到上限的 10 倍才算。</p>
<p><b>舊版對照</b>：這台沒有舊版，沒對照。</p>
<p><b>驗證</b>：在使用者那台 Ubuntu（GNOME 50）另開一個看不見的獨立桌面，用真的驅動程式和 Chrome for Testing 158 跑。兩個 Bot 輪流做兩輪：開網頁 0.6～1.0 秒，都進到自己的設定檔，中文打進欄位，做完各自關掉自己的視窗（約 0.1 秒），使用者的那個視窗留著。最多五個視窗（含縮小的）都叫得到前面，10～250 毫秒。新連線的第一次打字：修之前 5 次全部沒進去，修之後 3 次都進去。卡住的四個新測試，換回舊的行為都失敗，現在都通過。</p>
<p><b>限制</b>：①獨立桌面用的是 Chrome for Testing，不是使用者的 snap Chromium。②畫面縮放不是 100% 的桌面、GTK 的開檔視窗、貼進終端機，沒有在真的桌面試過。③KDE 照舊用驅動程式的清單。</p>
<p><b>沒驗證</b>：使用者真的桌面、<code>make check-all</code>。</p>

## 待搬：Bot 的回答預設只講結論（2027-01-02）

<p><b>來源</b>：使用者：「我覺得廢話太多，可以讓他就是講結論精簡一點嗎」。</p>
<p><b>改了</b>：<code>crates/agent/src/words.rs</code>（<code>WORK_RULES</code> 最後一條）、<code>crates/agent/src/prompt.rs</code>（<code>RENDER_NOTE</code> 開頭）、<code>prompt/tests.rs</code>、<code>docs/UI.md</code>。</p>
<p><b>決定</b>：①拿掉「預設圖形化為主、圖文穿插、忌純文字牆」和「圖文並茂展開重點與實例」，這兩句就是叫 Bot 寫長的；取代 12-24 的要求。②圖表的能力都留著，比文字好懂才畫；要報告或詳解才分節。③證據和「沒驗證」照舊要寫。④每個 Bot 都套用，不加設定。</p>
<p><b>舊版對照</b>：沒有對照舊版。</p>
<p><b>驗證</b>：新測試 <code>every_prompt_asks_for_the_conclusion_and_little_else</code> 改字句前失敗、改後通過；固定提示詞 6099 → 6097（上限 6100，沒調高）。</p>
<p><b>沒驗證</b>：真模型的回答實際短多少（這個環境沒有 husky），要跑 <code>cargo test -p anybot-agent eval_render_note -- --ignored --nocapture</code> 看 mean chars；<code>make check-all</code>。</p>
