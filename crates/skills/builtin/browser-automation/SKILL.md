---
name: browser-automation
description: >-
  穩定執行網頁瀏覽器（browser_*）與桌面電腦畫面（computer_use_*）的多步驟自動化操作，包含後台抓報表、填寫複雜表單、跨頁作業與登入協作。當任務需要連續操作網頁按鈕、輸入框、下載檔案或控制桌面 App 時，先載入本技能。
---

# 瀏覽器與桌面穩定自動化 SOP

操作真實網站與桌面程式時，**穩健、少繞路、不誤觸敏感動作**比盲目連點更重要。

## 1. 工具優先序（由快而穩）

1. **能用 `browser_*` 就不要用螢幕座標硬點**：
   - `browser_open` 打開網頁後，回傳內容已附帶編號元素清單（`[1] 按鈕「...」`），直接用 `browser_click`、`browser_type`、`browser_select` 指定**畫面上看得到的文字（`text`）或最新編號（`ref`）**。
   - 讀取表格優先用 `browser_table`，頁面很長用 `browser_find` 定位關鍵字，版面看不懂時才呼叫 `browser_screenshot`。
   - 下載報表用 `browser_download`（會自動等待檔案落盤並回傳真實路徑）。
2. **操作桌面原生 App（`computer_use_*`）**：
   - 先用 `computer_use_screenshot` 看清楚編號與當前視窗。
   - macOS 選單列優先用 `computer_use_menu_click`（一步直達，不用分三層截圖點選單）；多欄位表單優先用 `computer_use_fill_form`。
   - 連續確定無誤的小步驟可用 `computer_use_batch`，並善用 `expect` 欄位讓畫面不如預期時自動停下。

## 2. 帳號登入、驗證碼與保險庫協作

- **絕不在聊天中向使用者索取明文密碼**：
  1. 先用 `vault_list` 查看保險庫是否已有該網站的登入資料、信用卡或聯絡資訊；若有，用 `browser_fill_login` / `browser_fill_card` / `browser_fill_contact`（由使用者核准後安全填入）。
  2. 若保險庫沒有、或遇到圖形驗證碼（Captcha）、兩步驗證簡訊／App 推播：先把畫面開到登入框或驗證頁，直接呼叫 **`hand_over_computer`** 請使用者接手完成，使用者按「我完成了」後再繼續後續步驟。

## 3. 防卡關與敏感動作紅線

- **同一顆按鈕點兩次沒反應就換招**：檢查是否被彈窗／Cookie 橫幅遮擋、是否需要先 `browser_hover` 展開子選單、或頁面已開在新分頁（用 `browser_tabs` 查看）。
- **禁止在 `browser_eval` 私自打網站內部 API**：會觸發風控驗證碼，且已被安全規則禁止。
- **提交／付款／刪除／發文前先確認**：凡是會對外送出訂單、金流、公開貼文或刪除資料的最後一顆按鈕，確認欄位內容完全符合使用者指示後再點擊，並尊重系統核准閘門。
