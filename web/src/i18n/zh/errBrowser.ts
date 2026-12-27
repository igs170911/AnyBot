/** Getting a browser to work with: a download, the system's own, the person's Chrome. */
export const browser = {
  browser_get_ask: "這台沒有 Chrome 類的瀏覽器，要怎麼開網頁？",
  browser_get_download: "下載 Chromium（約 {mb} MB，只要一次）",
  browser_get_skip: "先不用",
  browser_get_system: "用系統的 {name}（不用下載）",
  browser_need_chrome:
    "這個動作（{action}）要 Chrome 類瀏覽器，系統的瀏覽器做不到。要下載 Chromium 嗎？",
  browser_safari_ask:
    "Safari 還沒允許遠端自動化。請打開 Safari，到「設定 › 進階」勾選「在選單列中顯示開發者功能」，再到選單列「開發」勾選「允許遠端自動化」。",
  browser_safari_retry: "開好了，再試",
  browser_allow: "請在 Chrome 按「允許」，讓 Bot 接上你的 Chrome（等 1 分鐘）",
  browser_downloading:
    "這台沒有瀏覽器，正在下載 Chromium {version}（約 {mb} MB），請稍等",
};
