# 一起改進 AnyBot

[English](#english)

回報錯誤、提想法、改文件、寫程式都歡迎。

## 回報錯誤、提想法

[開一個 Issue](https://github.com/igs170911/AnyBot/issues/new/choose)，照表單填就好。開之前先搜尋一下有沒有人提過。

安全漏洞不要開公開的 Issue，請照 [安全政策](SECURITY.md) 私下回報。

## 改程式

小修正可以直接開 PR。新功能、改操作流程、加新套件，請先開 Issue 談好做法再動手。

**1. 準備**

```sh
git clone https://github.com/igs170911/AnyBot.git
cd AnyBot
make hooks    # 裝 commit 前的檢查，只要跑一次
make run      # 建網頁，用測試資料起伺服器，再打開 http://localhost:7700
```

需要 Rust（版本釘在 `rust-toolchain.toml`）和 Node.js。

**2. 修改**

先讀 [`AGENTS.md`](../AGENTS.md)，那是開發規則的唯一來源，人和 AI agent 都適用。裡面提到的看板、測試用的模型和實機只有維護者連得到，外部貢獻者可以略過。最常碰到的幾條：

- 一個 PR 只做一件事。
- 修錯誤要附測試：在修之前會失敗，修好之後通過。
- 畫面上的字寫在 `web/src/i18n/`，中文和英文都要有。
- 改畫面前先讀 [`docs/UI.md`](../docs/UI.md)。
- 不要把金鑰、帳號或個人資料放進程式、截圖和測試資料。

**3. 檢查**

```sh
cargo test -p <套件> <名稱>                    # 你改到的 Rust 測試
(cd web && npm exec --no -- vitest run <檔>)   # 你改到的網頁測試
make check-full                                # 送出前：靜態檢查加全部單元測試
```

**4. 開 PR**

照範本寫清楚改了什麼、為什麼、怎麼驗證。改到畫面請附截圖。用 AI 寫的程式也可以，但你要自己看過、跑過，能說明它在做什麼。

參與這個專案，請遵守 [行為準則](CODE_OF_CONDUCT.md)。

---

<a id="english"></a>
# Contributing to AnyBot

Bug reports, ideas, documentation fixes, and code are all welcome, in Chinese or English.

**Bugs and ideas.** Search first, then [open an issue](https://github.com/igs170911/AnyBot/issues/new/choose). Report security problems privately, as described in the [security policy](SECURITY.md).

**Code.** Send small fixes as a pull request. For a new feature, a changed workflow, or a new dependency, open an issue first so we can agree on the approach.

1. Clone the repository, run `make hooks` once, then `make run` and open `http://localhost:7700`. You need Rust (the version is pinned in `rust-toolchain.toml`) and Node.js.
2. Read [`AGENTS.md`](../AGENTS.md) (in Chinese), the single source of the development rules. The task board, test models, and test machines it mentions are reachable only by the maintainer, so you can skip those parts. The rules you will meet most often:
   - One pull request does one thing.
   - A bug fix comes with a test that fails before the fix and passes after it.
   - Text on screen lives in `web/src/i18n/`, in both Chinese and English.
   - Read [`docs/UI.md`](../docs/UI.md) before changing the interface.
   - Keep keys, accounts, and personal data out of code, screenshots, and test data.
3. Run the tests you touched, then `make check-full` before you send it.
4. Fill in the pull request template, with screenshots for interface changes. Code written with AI is fine if you have read it, run it, and can explain it.

Please follow the [code of conduct](CODE_OF_CONDUCT.md).
