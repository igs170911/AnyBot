---
name: pdf
description: >-
  讀取、擷取、合併、拆分、填寫表單或全新排版產出 PDF 檔案（.pdf）。當使用者要求處理 PDF、從 PDF 抓表格／文字、合併拆分頁面、加浮水印、OCR 掃描檔或製作可列印的 PDF 報告時，先載入本技能。
---

# PDF 處理與生成指南

處理或產出 `.pdf` 時，請依任務類型選擇最穩定的工具路徑，並在交付前完成視覺檢查。

## 1. 快速選工具

- **只需讀文字內容**：先直接用 AnyBot 內建的 `read_file`（已內建 PDF 文字擷取）；若遇到雙欄排版錯亂、複雜表格或需頁碼定位，改用 `pdfplumber` 或 `pdftotext -layout`。
- **檢查頁數、書籤、表單欄位、合併與拆分**：使用本技能隨附的 `scripts/pdf_tool.py`（可用 `use_skill` 帶 `file: "scripts/pdf_tool.py"` 讀取，或直接在本機技能路徑執行）。
- **掃描圖片型 PDF（純影像無文字）**：用 `pdftoppm -png -r 200 input.pdf page` 轉成 PNG 後讀取畫面，或搭配 `pytesseract` / `ocrmypdf` 做 OCR。
- **全新生成高品質繁體中文 PDF**：
  - **首選（HTML → Chromium 列印成 PDF）**：寫出乾淨的 HTML + CSS（設定 `@page { size: A4; margin: 18mm; }`、載入系統繁中字型 `Noto Sans CJK TC` / `PingFang TC`），再用 headless Chromium 轉出向量 PDF，排版、表格分頁與中日韓字型支援最穩定。
  - **程式化報表（ReportLab）**：務必先註冊支援繁體中文的 TTF/OTF 字型（不可直接用預設 Helvetica，否則中文字會變成黑方塊 `■`）。

## 2. 使用隨附腳本 `scripts/pdf_tool.py`

若環境尚未安裝 `pypdf`，在虛擬環境或使用 `--break-system-packages` 安裝 `pypdf` 後即可執行：

```bash
# 查看頁數、尺寸、文字密度與表單欄位（判斷是否為掃描檔或可填表單）
python3 pdf_tool.py inspect input.pdf

# 合併多份 PDF
python3 pdf_tool.py merge output.pdf part1.pdf part2.pdf

# 擷取指定頁碼範圍（1-based，支援 1-3,5,8-10）
python3 pdf_tool.py slice input.pdf output.pdf "1-3,5"
```

## 3. HTML 轉向量 PDF 標準作法（繁體中文最穩）

在「Bot 的電腦」（內建 Chromium 與 `fonts-noto-cjk`）或 macOS 上：

```css
@page { size: A4; margin: 18mm 16mm; }
body {
  font-family: "PingFang TC", "Noto Sans CJK TC", "Microsoft JhengHei", sans-serif;
  color: #18181b; line-height: 1.65; font-size: 10.5pt;
}
h1, h2, h3 { break-after: avoid; color: #0f172a; }
table { width: 100%; border-collapse: collapse; break-inside: auto; }
tr { break-inside: avoid; }
th, td { border-bottom: 1px solid #e4e4e7; padding: 7px 10px; text-align: left; }
thead { display: table-header-group; }
```

轉檔指令（Linux / Bot 的電腦）：
```bash
chromium --headless --disable-gpu --no-pdf-header-footer --print-to-pdf=output.pdf file:///完整路徑/report.html
```

## 4. 交付前視覺驗收（必做）

產出或修改 PDF 後，**不要只看指令成功就交件**：
1. 執行 `pdftoppm -png -r 150 -f 1 -l 3 output.pdf preview_page` 將前幾頁與最後一頁轉成圖片。
2. 檢查是否有**中文亂碼／豆腐字、表格超出右邊界、標題孤立在頁尾、頁碼重疊**。
3. 確認無誤後，呼叫 `send_file` 把成品 PDF 傳進對話讓使用者直接預覽下載。
