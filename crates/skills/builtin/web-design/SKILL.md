---
name: web-design
description: >-
  設計與建置高品質網頁、互動式儀表板、工具小程式或個人專頁，並透過 open_for_person 預覽或 publish_site 發布上線。當使用者要求做一個網頁、小工具、活動頁、作品集、數據儀表板或公開網站時，先載入本技能。
---

# 現代網頁與互動儀表板設計指南

在 AnyBot 中製作網頁時，目標是產出**具有真實設計感、零外部壞連、手機與桌機皆好讀且可直接互動**的作品，絕不產出廉價 AI 罐頭樣板。

## 1. 選對交付方式：AnyBot 頁面 vs 獨立網頁

- **持續更新的研究追蹤、文字報告與簡單統計圖**：優先使用 `write_page`（支援 `stats` 數字磚、`steps` 進度與 `mermaid` 圖表，手機與桌面原生閱讀最舒服）。
- **互動小工具、自訂視覺設計、計算機、遊戲、Landing Page 或要分享給外部讀者的網站**：建立獨立的 `index.html`（或資料夾含 `index.html` + `styles.css` + `app.js`），完成後：
  - 本機給使用者看：呼叫 `open_for_person` 或 `send_file`
  - 發布成公開網址：呼叫 `publish_site`（注意：發布在 AnyBot 伺服器上的網站會在沙盒 CSP 下執行，支援完整的 JavaScript、表單與下載，請確保靜態資源皆為相對路徑或內嵌 SVG，不依賴可能失效的第三方圖片連結）

## 2. 視覺設計鐵則（拒絕 AI 罐頭審美）

1. **先定視覺調性再寫程式**：
   - **編輯雜誌風（Editorial）**：溫潤米白底 `#FAF8F5`、深炭黑字 `#18181B`、細邊線 `#E5E0D8`、高對比大標題。
   - **精密儀表板（Swiss / Precision）**：極簡冷灰底 `#F8FAFC`（或純黑灰深色模式 `#0B0D12` + 表面 `#131720`）、`1px` 細框線、等寬數字 `font-variant-numeric: tabular-nums`。
   - **品牌海報風（Bold Studio）**：明確主色（如赤陶紅 `#C2410C`、松針綠 `#14532D`、深海藍 `#0F172A`）搭配留白與幾何分割。
2. **嚴格禁止的 AI 壞習慣**：
   - 禁止無腦套用「藍紫漸層按鈕＋三張一模一樣的圓角白卡片＋Emoji 當圖示」。
   - 圖示一律使用乾淨的 inline `<svg>`（`stroke-width="1.75"`，線條一致），不要在正式 UI 按鈕塞滿 Emoji。
   - 繁體中文字型堆疊必含 `"PingFang TC", "Noto Sans CJK TC", "Microsoft JhengHei", system-ui, sans-serif`，內文行高 `1.65`、字距微調，標題與數字拉開明確字級落差。
3. **真實互動與 RWD**：
   - 所有篩選器、Tab 切換、搜尋框、計算滑桿都必須有真實可運作的 JavaScript 狀態，不放按了沒反應的假按鈕。
   - 支援手機窄螢幕（`375px` 起）：表格加橫向捲動容器，網格在窄螢幕自動收合為單欄。

## 3. 發布前自檢

需要完整檢查清單與 CSS 變數起手式時，請呼叫 `use_skill` 帶 `file: "references/design-checklist.md"` 讀取，並在瀏覽器實際打開畫面截圖確認無破版後再交付。
