/** Chat: the ⋯ menu of a message. */
export const chat = {
  menu: {
    copy: "複製",
    quote: "引用回覆",
    plain: "複製成純文字",
    select: "選取文字",
    fork: "從這裡開新對話",
  },
  context: {
    label: "對話長度",
    used: "用了 {pct}%",
    detail: "約 {tokens}／{window} token",
    explain: "超過 {start}% 會在背景整理舊的內容，到 {stop}% 會先停下來整理。",
    summarize: "整理對話",
    working: "整理中…",
    done: "已經整理過一次",
  },
  activity: {
    shell: "正在執行指令：{cmd}",
    read: "正在讀 {path}",
    edit: "正在改 {path}",
    list: "正在看資料夾 {path}",
    search: "正在搜尋 {pattern}",
    terminal: "正在操作終端機",
    tool: "正在使用 {name}",
  },
  stepsLine: {
    count: "{n} 個步驟",
    running: "{n} 個執行中",
    hide: "收起步驟",
  },
};
