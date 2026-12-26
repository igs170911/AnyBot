# 安裝方式

[回 README](../README.md) · [English](INSTALL.en.md)

## 一般使用：貼一行，或下載雙擊

**貼一行**（不用先裝任何東西，會核對下載的檔案）：

Mac、Linux，在「終端機」貼上：

```sh
curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh
```

Windows，在「PowerShell」貼上：

```powershell
irm https://raw.githubusercontent.com/igs170911/AnyBot/main/install.ps1 | iex
```

**或下載安裝檔，雙擊打開**：

| 你的電腦 | 下載 |
|---|---|
| Windows 10／11 | [.exe](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-windows-setup-x86_64.exe) |
| Mac（M1 以後） | [.pkg](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-macos-pkg-aarch64.pkg) |
| Mac（Intel） | [.pkg](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-macos-pkg-x86_64.pkg) |
| Ubuntu／Debian 桌面 | [.deb](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-linux-desktop-deb-x86_64.deb) |
| Fedora 桌面 | [.rpm](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-linux-desktop-rpm-x86_64.rpm) |
| 伺服器、ARM Linux | [全部檔案](https://github.com/igs170911/AnyBot/releases/latest) |

安裝檔還沒有付費的簽章，第一次打開會被系統擋下來：Windows 按「其他資訊 → 仍要執行」；Mac 到「系統設定 → 隱私權與安全性」按「仍要打開」。用貼一行的方式不會遇到。

- 裝好會自己打開，之後開機登入就在。沒有桌面的 Linux 會印出要用瀏覽器打開的網址，**馬上打開設密碼**（設好之前，同一個網路的人都能設）。
- Linux 需要 Ubuntu 22.04、Debian 12、Fedora 36 或更新的版本。
- 更新：再貼一次同一行（Mac 先結束 AnyBot）。對話和設定都會留著。
- 移除：Windows 在「設定 → 應用程式」；用一行裝的 Linux 和 Mac 執行 `curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh -s -- --uninstall`。
- 需要的東西會一起裝：Node.js（接 Claude Code、Codex 用）、沒有瀏覽器時的 Chromium、看螢幕和操作螢幕的元件，AnyBot 第一次啟動會自己在背景下載，不用密碼（Mac、Windows、Linux 都一樣，要連網，大約幾分鐘）。Linux 的 LibreOffice、中文字型、Python、`bubblewrap` 等系統套件，貼一行的方式會問一次密碼一起裝，`.deb`、`.rpm` 由套件管理器一起裝（用 `dpkg -i`、`rpm -i` 不會，改用 `sudo apt install ./檔名.deb`、`sudo dnf install ./檔名.rpm`）。
- Mac 的 LibreOffice（預覽 Word、PowerPoint）和 Python 要靠 Homebrew：貼一行時有 Homebrew 就一起裝，沒有就先裝 Homebrew，再到「管理 → 系統 → 這台電腦」按安裝。
- 少了什麼、沒裝成功的，都列在「管理 → 系統 → 這台電腦」，可以再按安裝。Claude Code、Codex、OpenCode 本身是各家的程式，要自己裝和登入。
- 讓這台當另一台 AnyBot 的手腳：`curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh -s -- hands <主機> <配對碼>`。

## 所有方式

```mermaid
flowchart TD
  start{"你要怎麼裝？"} -->|有原始碼、Mac 或 Linux| src["sh install.sh app<br/>缺什麼自己補、建好主機和桌面程式"]
  start -->|拿到安裝包| pkg{"哪個平台？"}
  pkg --> mac[".pkg → 雙擊"]
  pkg --> deb[".deb → sudo apt install"]
  pkg --> rpm[".rpm → sudo dnf install"]
  pkg --> win["AnyBot-Setup.exe → 雙擊"]
  start -->|只要一個執行檔| bin["make release<br/>target/release/anybot"]
  start -->|這台當手腳| hand["anybot join 主機 配對碼"]
```

## install.sh 的選項（有原始碼時）

| 指令 | 做什麼 |
|---|---|
| `sh install.sh app` | 這台當主機，含桌面程式（同 `make install`，`make uninstall` 移除） |
| `sh install.sh hands <主機> <配對碼>` | 這台當手腳 |
| `sh install.sh needs` | 只補需要的工具 |
| `sh install.sh --print` | 用 JSON 印出這台的狀況，不動手 |
| `--dry-run` | 只看會做什麼 |
| `--yes` | 不再一一確認 |
| `--bin <執行檔>`／`--from <發行網址>` | 用現成的執行檔，或從發行來源下載（讀和自動更新同一份 `latest.json`，核對 SHA-256） |

`app`（`make install`）裝完會列出這台找得到哪些 Claude Code、Codex、OpenCode；沒有的一個一個問要不要裝（用各家官方的一行安裝，預設不裝；`--yes` 或沒有終端機時只印出指令）。Claude Code 和 Codex 要靠 Node.js 22 以上才接得上，沒有或太舊時 AnyBot 會自己從 nodejs.org 下載一份核對過的到 `~/AnyBot/.tools/node`，不用密碼、不動系統原本的。
有桌面時，`app` 和 `hands` 都會先把看螢幕、操作螢幕要用的元件下載好（AnyBot 自己帶的，不用密碼）；下載不到會說原因，安裝照樣完成，之後 AnyBot 啟動時或在「管理 → 機器」按「重試螢幕操作」再試。
主機在背景跑時也找得到你終端機用得到的程式（登入 shell 的 PATH、`~/.local/bin`、`~/.opencode/bin`、nvm、Homebrew 等），做法在 `scripts/native/anybot-run`。

Linux：App 選單出現「AnyBot」、主機在背景跑（登入就啟動）、有 `anybot` 指令。Mac：「AnyBot」放進應用程式。Windows 用 `install.ps1`。
`make desktop` 只建桌面版（Mac 出 `AnyBot.app`，Linux 出 `anybot-desktop`），在 `target/desktop/release/`，旁邊放主機程式 `anybot-host`：這台沒有 AnyBot 在跑時，桌面程式會自己啟動它。
需要的工具清單在 `crates/core/src/needs.rs`，改了要跑 `make gen-types` 更新 `install.sh` 裡那一段。

## 原生安裝包（開發預覽）

從原始碼打包時，在相應平台執行下表指令。成品在 `target/native/`，打包不會安裝或啟動服務。使用成品的電腦不需要 Rust 或 Node.js。

| 平台 | 開發者打包 | 使用者安裝 |
| --- | --- | --- |
| macOS | `make package-mac` | 雙擊對應架構的 `.pkg`，安裝到啟動磁碟。僅供本機測試，尚未公證 |
| Debian / Ubuntu 桌面 | `make package-deb-desktop` | 在成品目錄執行 `sudo apt install ./anybot-desktop_*.deb`，從選單開啟 |
| Debian / Ubuntu 伺服器 | `make package-deb` | 在成品目錄執行 `sudo apt install ./anybot_*.deb`，用 `anybot status` 確認開機常駐 |
| Windows | Inno Setup 6 的 ISCC.exe 加入 PATH 後執行 `.\\scripts\\native\\windows.ps1` | 雙擊 `AnyBot-Setup.exe`，缺 WebView2 時會連網安裝 |

macOS 和 Windows 安裝時請先離開舊版，完成後在新終端機輸入 `anybot` 開啟 App。初次開啟選擇這台電腦，即可使用本機主機與已授權的工具。操作另一台電腦仍要配對。Mac 登入項目只為安裝當下登入的使用者設定。

Linux 兩個套件擇一，支援 systemd。桌面版需要支援 XDG 自動啟動的桌面，在登入後啟動。伺服器版用 `sudo dpkg -i`、`sudo apt install` 或圖形安裝程式安裝時，會用安裝者自己的帳號執行，資料在 `~/.local/share/anybot`，所以看得到這台已經登入好的 Claude Code、Codex、Gemini 等；直接用 root 安裝則用獨立帳號 `anybot` 與 `/var/lib/anybot`。之後要換帳號用 `sudo anybot run-as <帳號>`（舊資料會複製過去，不會刪除）。兩版的服務都會帶上使用者登入 shell 的 PATH 和 `~/.local/bin`、nvm 等常見位置。先在受信任網路完成首次密碼設定。兩版都可用 `anybot logs` 看日誌，伺服器版用 `sudo anybot restart` 重啟。若先前用 install.sh 安裝，先移除舊的使用者服務與捷徑，避免它們優先於系統套件。尚未提供 APT 套件庫。

### 手腳常駐與更新

在主機的「管理 → 機器」取得配對指令，在已安裝的電腦執行 `anybot join <主機> <配對碼>`。Linux 伺服器版請加 `sudo`。配對成功後可關閉終端機。macOS 由 LaunchAgent、Linux 由 systemd、Windows 由登入項目恢復連線（Windows 安裝時需勾選登入啟動）。桌面操作仍需使用者登入並授權。配對資料與 Host 分開，舊版手動指定 `--data` 的前景模式仍可用。

- macOS 和 Linux 用 `anybot hand-status` 查詢，`anybot hand-stop` 停止並取消自動啟動，`anybot join` 用原配對恢復。移除 App 前先停手腳。Windows 可在啟動應用程式停用 AnyBot Hand。
- Fedora 桌面用 `make package-rpm-desktop`，伺服器用 `make package-rpm`，需要 rpmbuild。成品可用 `sudo dnf install ./檔名.rpm` 安裝。無套件管理員可用 `make release` 產生的單檔 `target/release/anybot`，單檔本身不會註冊服務。
- 設定更新來源並開啟每天自動檢查後，主機會自動下載適用的新版安裝包，核對 Ed25519 簽章、大小和 SHA-256。確認更新後會先備份。Mac 和 Windows 在主機開啟安裝程式，Linux 顯示已驗證的本機路徑，由管理員用 apt 或 dnf 安裝。更新後重新登入或重啟服務。獨立執行檔保留原有更新和回退機制。安裝版手腳跟著本機套件更新。

### 發行者

平常發佈只要在 GitHub 按一下：三個檔的版本（`Cargo.toml`、`desktop/Cargo.toml`、`desktop/tauri.conf.json`）改成新的，合進 main 後到 [Actions → Release](https://github.com/igs170911/AnyBot/actions/workflows/release.yml) 按「Run workflow」。它在 Mac、Windows、Linux 各自打包、裝起來確認有回應，再發佈成 GitHub Release（標籤就是版本，例如 `0.1.0`），上面的一行指令和下載連結就會拿到新的。改到打包的 PR 會先跑同一套，但不發佈。

AnyBot 自己的「更新」要簽章：把 `base64 -w0 ~/.config/anybot-dev/release.key` 的輸出存成 repo 的 Actions secret `ANYBOT_RELEASE_KEY`，更新來源填 `https://github.com/igs170911/AnyBot/releases/latest/download`。沒有這個 secret 也能發佈和安裝，只是 AnyBot 不能自己更新。

自己在各台機器打包：


- Mac 正式發行用 `sh scripts/native/sign-mac.sh <應用程式簽章身分> <安裝包簽章身分> <公證設定名稱>`，會送 Apple 公證並驗證票證。Windows 用 `scripts/native/windows.ps1 -CertificateThumbprint <指紋> -TimestampUrl <時間戳網址>`，需要 Windows SDK 的 signtool。Windows 建置會下載並驗證 Microsoft 的 WebView2 安裝工具，目標電腦缺執行環境時會連網補裝。
- 每個平台在自己的建置機產出對應架構。把同版本成品集中後執行 `python3 -I scripts/native/release.py <更新來源HTTPS網址> <類型>:<架構>:<檔案> ...`，可加 `--notes-zh` 和 `--notes-en` 指向發行說明，`--unsigned` 不簽章。類型有 `macos-pkg`、`windows-setup`、`linux-deb`、`linux-desktop-deb`、`linux-rpm`、`linux-desktop-rpm`，單檔用 `linux`、`windows`、`macos`。架構用 `aarch64` 或 `x86_64`。
- 工具讀取本機既有的發行私鑰，驗證與程式內的公鑰相符。輸出在 `target/native/feed-版本/`。先發佈版本資料夾，再發布清單和簽章。工具不會自行上傳。

