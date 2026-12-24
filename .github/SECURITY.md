# 安全政策

[English](#english)

AnyBot 會操作電腦、讀檔案、跑指令，所以安全問題會優先處理。

## 怎麼回報

**請不要開公開的 Issue。** 用 GitHub 的 [私下回報表單](https://github.com/igs170911/AnyBot/security/advisories/new)，只有你和維護者看得到。

請寫上：

- 會造成什麼後果
- 重現的步驟
- AnyBot 的版本（管理 → 系統 → 更新）和作業系統
- 用哪個模型、Bot 的權限選哪一種

請先把金鑰、密碼和個人資料遮掉。修好並發佈之前，請不要公開細節。想在公告裡署名，回報時說一聲。

## 支援的版本

安全修正只做在最新版和 `main`。回報前請先更新，確認問題還在。

## 哪些算安全問題

- 沒登入就能讀到資料或下指令
- Bot 繞過權限規則、核准卡或指令沙盒
- 讀到或改到 AnyBot 自己的資料庫、金鑰、權限規則
- 密碼或金鑰出現在對話、日誌或送給模型的內容裡
- 網頁、檔案或訊息裡的文字，讓 Bot 沒問過你就做了規則說要先問的事
- 配對、手腳連線或更新的驗證可以被騙過

## 已知的限制

這些是目前的設計，不用當成漏洞回報，想改善歡迎開 Issue：

- Windows 還沒有指令沙盒，所以「照規則」時每個指令都會先問。
- 選「全部放行」後，Bot 不會再逐項詢問。
- 使用雲端模型時，Bot 讀到的內容會送到該服務。
- 預設讓同一個網路的裝置連得到，靠密碼保護。不要直接開到公開的網路上。

---

<a id="english"></a>
# Security policy

AnyBot controls a computer, reads files, and runs commands, so security problems come first.

**Reporting.** Please do not open a public issue. Use GitHub's [private report form](https://github.com/igs170911/AnyBot/security/advisories/new), which only you and the maintainer can see. Describe the impact, the steps to reproduce it, your AnyBot version (Manage → System → Update), your operating system, the model, and the Bot's permission mode. Remove keys, passwords, and personal data first. Please keep the details private until a fix is released, and say so if you would like to be credited.

**Supported versions.** Security fixes go into the latest release and `main` only.

**In scope**

- Reading data or giving commands without signing in
- A Bot getting around permission rules, approval cards, or the command sandbox
- Reading or changing AnyBot's own database, keys, or permission rules
- Passwords or keys showing up in chats, logs, or what is sent to a model
- Text in a web page, file, or message making a Bot skip an approval that the rules require
- Fooling the checks on pairing, connections between computers, or updates

**Known limits, not vulnerabilities**

- Windows has no command sandbox yet, so under the default rules every command asks first.
- With everything allowed, a Bot no longer asks about each step.
- With a cloud model, what the Bot reads is sent to that service.
- Devices on the same network can reach AnyBot by default, protected by a password. Do not expose it directly to the internet.
