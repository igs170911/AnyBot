---
name: skill-creator
description: >-
  幫使用者設計、撰寫、封裝或改進 AnyBot 技能（相容 Agent Skills SKILL.md 資料夾標準與隨附腳本）。當使用者說「幫我做一個技能」、「把這套流程存成技能」、「寫一個 SKILL.md」或想優化現有技能時，先載入本技能。
---

# 技能產生器（Skill Creator）指南

AnyBot 的技能採用相容 **Agent Skills（`SKILL.md`）** 的三層漸進式架構：
1. **目錄層（Frontmatter `name` + `description`）**：常駐在 Bot 系統提示詞中，決定 Bot **何時會想到要載入這張技能**。
2. **流程層（`SKILL.md` 內文）**：呼叫 `use_skill` 時才載入，寫明精簡可執行的 SOP、工具選用與驗收標準（控制在 300 行以內）。
3. **資源層（選填 `scripts/`、`references/`、`assets/`）**：隨附在技能資料夾內的驗證腳本、長篇參考規範或模板檔，按需讀取或執行，不佔用對話額度。

## 1. 建立新技能的四個步驟

### 第一步：釐清需求（已經聊清楚就不用重問）
若使用者只給了一句模糊主題，簡短問清楚最多 2–3 個問題：
- **觸發情境**：以後你說什麼話、或遇到什麼任務時，希望 Bot 自動用這個技能？
- **輸入與產出**：每次會給什麼資料？最後要產出檔案（什麼格式）、更新頁面，還是回報固定格式摘要？
- **偏好與紅線**：有沒有固定要用的網站、工具、語氣，或絕對不能做的事？

### 第二步：寫好關鍵的 `description`
`description` 是觸發關鍵，不要只寫「處理週報」，要寫成**「做什麼＋什麼時候觸發」**：
- 佳：`整理團隊本週進度、Git 紀錄與待辦事項並產出固定格式週報。當使用者要求寫週報、彙整本週工作或準備週會摘要時，先載入本技能。`

- 若這是使用者要自己決定何時開始的做事方式（例如先規劃再動手），用 `save_skill` 的 `invoke: "manual"`（或 SKILL.md frontmatter 寫 `invoke: manual`）：Bot 不會自己挑它，只有使用者打 `/名稱` 才用。

### 第三步：決定是否需要隨附 `files`（腳本或參考檔）
- 若流程包含**重複且容易出錯的資料轉換、格式檢查或固定模板**，把程式碼抽成 `scripts/<name>.py` 或 `assets/<template>`，一併透過 `save_skill` 的 `files` 參數存入技能資料夾，並在 `SKILL.md` 說明如何執行或用 `use_skill(name, file)` 讀取。
- 若只是純操作步驟與寫作規範，單獨寫好 `instructions` 即可。

### 第四步：呼叫 `save_skill` 落盤並實測
呼叫 `save_skill` 儲存（會自動寫入 `<資料夾>/skills/<slug>/SKILL.md` 與隨附檔案，所有 Bot 立即可用）：

```json
{
  "name": "weekly-report",
  "description": "整理本週工作進度並產出結構化週報。當使用者要求寫週報或彙整每週進度時，先載入本技能。",
  "instructions": "# 每週進度週報 SOP\n\n1. ...\n2. ...",
  "files": [
    {
      "path": "references/template.md",
      "content": "## 本週重點成果\n- ...\n"
    }
  ]
}
```

存好後告訴使用者技能名稱、觸發方式，並詢問要不要直接拿手邊的一個例子試跑一次來微調。
