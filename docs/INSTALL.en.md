# How to Install

[Back to README](../README.en.md) · [繁體中文](INSTALL.md)

## For most people: paste one line, or download and double-click

**Paste one line** (nothing to install first; the download is checked):

Mac or Linux, in Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh
```

Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/igs170911/AnyBot/main/install.ps1 | iex
```

**Or download an installer and double-click it**:

| Your computer | Download |
|---|---|
| Windows 10/11 | [.exe](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-windows-setup-x86_64.exe) |
| Mac (M1 or later) | [.pkg](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-macos-pkg-aarch64.pkg) |
| Mac (Intel) | [.pkg](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-macos-pkg-x86_64.pkg) |
| Ubuntu / Debian desktop | [.deb](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-linux-desktop-deb-x86_64.deb) |
| Fedora desktop | [.rpm](https://github.com/igs170911/AnyBot/releases/latest/download/anybot-linux-desktop-rpm-x86_64.rpm) |
| Servers, ARM Linux | [All files](https://github.com/igs170911/AnyBot/releases/latest) |

The installers do not have a paid signature yet, so the system blocks the first open. On Windows choose "More info → Run anyway". On a Mac choose "Open Anyway" in System Settings → Privacy & Security. The one-line install does not run into this.

- It opens by itself when done, and starts when you log in. On Linux without a desktop it prints the address to open in a browser: **open it right away and set a password** (until then, anyone on the same network can).
- Linux needs Ubuntu 22.04, Debian 12, Fedora 36 or newer.
- To update, paste the same line again (on a Mac, quit AnyBot first). Your chats and settings stay.
- To remove: on Windows, Settings → Apps. On a Mac, or Linux installed with the one line, `curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh -s -- --uninstall`.
- What it needs comes with it: Node.js (connects Claude Code and Codex), a Chromium when there is no browser, and what looking at and working the screen takes. AnyBot downloads them itself in the background at its first start, with no password (the same on Mac, Windows and Linux; it needs the internet and takes a few minutes). On Linux the system packages (LibreOffice, Chinese fonts, Python, `bubblewrap`…) are installed too: the one line asks for your password once, and `.deb` and `.rpm` bring them through the package manager (`dpkg -i` and `rpm -i` do not: use `sudo apt install ./file.deb` or `sudo dnf install ./file.rpm`).
- On a Mac, LibreOffice (previews of Word and PowerPoint files) and Python come from Homebrew: the one line installs them when Homebrew is there. Without it, install Homebrew first, then press Install in Manage → System → This computer.
- Whatever is missing or did not install is listed in Manage → System → This computer, where you can install it again. Claude Code, Codex and OpenCode themselves are their makers' programs: install and sign in to those yourself.
- To make this computer a hand of another AnyBot: `curl -fsSL https://raw.githubusercontent.com/igs170911/AnyBot/main/install.sh | sh -s -- hands <host> <pairing-code>`.

## Every way

```mermaid
flowchart TD
  start{"How do you want to install?"} -->|have the source code, Mac or Linux| src["sh install.sh app<br/>fills in what is missing, builds the host and desktop app"]
  start -->|got an installer| pkg{"Which platform?"}
  pkg --> mac[".pkg → double-click"]
  pkg --> deb[".deb → sudo apt install"]
  pkg --> rpm[".rpm → sudo dnf install"]
  pkg --> win["AnyBot-Setup.exe → double-click"]
  start -->|just one executable| bin["make release<br/>target/release/anybot"]
  start -->|make this computer a hand| hand["anybot join host pairing-code"]
```

## install.sh options (with the source code)

| Command | What it does |
|---|---|
| `sh install.sh app` | Make this computer a host, with the desktop app (same as `make install`; `make uninstall` removes it) |
| `sh install.sh hands <host> <pairing-code>` | Make this computer a hand |
| `sh install.sh needs` | Only install the tools that are needed |
| `sh install.sh --print` | Print this computer's state as JSON, change nothing |
| `--dry-run` | Only show what it would do |
| `--yes` | Stop asking for confirmation each time |
| `--bin <executable>` / `--from <release-url>` | Use an existing executable, or download from a release source (reads the same `latest.json` as auto-update, and checks SHA-256) |

After `app` (`make install`), it lists which of Claude Code, Codex and OpenCode it can find here, and asks one by one whether to install the others (each maker's own one-line install, not installed by default; with `--yes` or without a terminal it only prints the command). Claude Code and Codex are connected through Node.js 22 or newer: when it is missing or too old, a checked copy from nodejs.org goes in `~/AnyBot/.tools/node`, with no password and your system's own left alone.
With a desktop, `app` and `hands` also download what seeing and working the screen needs (AnyBot brings it, no password). If that fails, it says why and the install still finishes; AnyBot tries again when it starts, or press "Retry screen control" in Manage → Machines.
The background host finds the programs your terminal does (your login shell's PATH, `~/.local/bin`, `~/.opencode/bin`, nvm, Homebrew and so on); see `scripts/native/anybot-run`.

Linux: "AnyBot" appears in the app menu, the host runs in the background (starts at login), and you get the `anybot` command. Mac: "AnyBot" goes into Applications. Windows uses `install.ps1`.
`make desktop` builds only the desktop app (`AnyBot.app` on Mac, `anybot-desktop` on Linux) in `target/desktop/release/`, with the host program `anybot-host` next to it. If no AnyBot is running on this computer, the desktop app starts it by itself.
The list of needed tools is in `crates/core/src/needs.rs`. After you change it, run `make gen-types` to update that section in `install.sh`.

## Native installers (developer preview)

When packaging from source, run the command in the table on the matching platform. The output is in `target/native/`. Packaging does not install or start any service. A computer that uses the output does not need Rust or Node.js.

| Platform | Developer packaging | User install |
| --- | --- | --- |
| macOS | `make package-mac` | Double-click the `.pkg` for your architecture. It installs to the startup disk. For local testing only. Not notarized yet |
| Debian / Ubuntu desktop | `make package-deb-desktop` | In the output folder, run `sudo apt install ./anybot-desktop_*.deb`, then open it from the menu |
| Debian / Ubuntu server | `make package-deb` | In the output folder, run `sudo apt install ./anybot_*.deb`, then use `anybot status` to confirm it runs at boot |
| Windows | Add Inno Setup 6's ISCC.exe to PATH, then run `.\\scripts\\native\\windows.ps1` | Double-click `AnyBot-Setup.exe`. If WebView2 is missing, it is installed over the network |

On macOS and Windows, remove the old version before installing. When it finishes, type `anybot` in a new terminal to open the app. On first launch, choose this computer. Then you can use the local host and the tools you have allowed. Using another computer still needs pairing. The Mac login item is set only for the user who was logged in during install.

For Linux, pick one of the two packages. Both need systemd. The desktop package needs a desktop that supports XDG autostart, and it starts after login. Installed with `sudo dpkg -i`, `sudo apt install` or a graphical installer, the server package runs as the account of the person who installed it, with its data in `~/.local/share/anybot`, so it sees the Claude Code, Codex, Gemini… already signed in on this computer. Installed by root itself, it uses its own account `anybot` and `/var/lib/anybot`. To change the account later, run `sudo anybot run-as <account>` (old data is copied over, not deleted). Both packages start their services with the login shell's PATH plus `~/.local/bin`, nvm and other usual places. Do the first password setup on a trusted network. With both, `anybot logs` shows the logs. With the server package, `sudo anybot restart` restarts it. If you installed with install.sh before, remove the old user service and shortcuts first, so they do not take priority over the system package. There is no APT repository yet.

### Hands that keep running, and updates

On the host, open "Manage → Machines" to get the pairing command. On the installed computer, run `anybot join <host> <pairing-code>`. On the Linux server package, add `sudo`. After pairing works, you can close the terminal. It reconnects by itself: with a LaunchAgent on macOS, systemd on Linux, and a login item on Windows (tick "start at login" during Windows install). Desktop control still needs the user to be logged in and to give permission. Pairing data is kept apart from the Host. The old foreground mode with `--data` still works.

- On macOS and Linux, `anybot hand-status` checks it, `anybot hand-stop` stops it and cancels auto-start, and `anybot join` brings it back with the old pairing. Stop the hand before you remove the app. On Windows, you can turn off AnyBot Hand in Startup apps.
- For a Fedora desktop, use `make package-rpm-desktop`. For a server, use `make package-rpm`. You need rpmbuild. Install the output with `sudo dnf install ./<file>.rpm`. If there is no package manager, use the single file `target/release/anybot` made by `make release`. The single file does not register a service by itself.
- After you set an update source and turn on the daily check, the host downloads the matching new installer by itself. It checks the Ed25519 signature, size, and SHA-256. After you confirm the update, it backs up first. On Mac and Windows, the host opens the installer. On Linux, it shows the verified local path, and an admin installs it with apt or dnf. After the update, log in again or restart the service. A standalone executable keeps its own update and rollback. An installed hand updates along with the local package.

### For publishers

Publishing is one click on GitHub: raise the version in `Cargo.toml`, `desktop/Cargo.toml` and `desktop/tauri.conf.json`, merge to main, then press "Run workflow" at [Actions → Release](https://github.com/igs170911/AnyBot/actions/workflows/release.yml). It packages on Mac, Windows and Linux, installs each package and checks that it answers, then publishes a GitHub Release whose tag is the version (for example `0.1.0`). The one-line install and the download links above then get the new one. A pull request that changes the packaging runs the same steps without publishing.

AnyBot's own update needs a signature: save the output of `base64 -w0 ~/.config/anybot-dev/release.key` as the repository's Actions secret `ANYBOT_RELEASE_KEY`, and set the update source to `https://github.com/igs170911/AnyBot/releases/latest/download`. Without the secret, publishing and installing still work, but AnyBot cannot update itself.

To package by hand on each computer:


- For an official Mac release, use `sh scripts/native/sign-mac.sh <app-signing-identity> <installer-signing-identity> <notarization-profile-name>`. It sends the build to Apple for notarization and checks the ticket. For Windows, use `scripts/native/windows.ps1 -CertificateThumbprint <thumbprint> -TimestampUrl <timestamp-url>`. It needs signtool from the Windows SDK. The Windows build downloads and checks Microsoft's WebView2 installer tool. If the target computer lacks the runtime, it installs it over the network.
- Each platform builds its own architecture on its own build machine. Put the same-version outputs together, then run `python3 -I scripts/native/release.py <update-source-HTTPS-url> <type>:<arch>:<file> ...`. You can add `--notes-zh` and `--notes-en` to point at release notes, and `--unsigned` to skip the signature. The types are `macos-pkg`, `windows-setup`, `linux-deb`, `linux-desktop-deb`, `linux-rpm`, `linux-desktop-rpm`. For a single file, use `linux`, `windows`, `macos`. The architecture is `aarch64` or `x86_64`.
- The tool reads the release private key that is already on this computer, and checks that it matches the public key inside the program. The output goes to `target/native/feed-<version>/`. Publish the version folder first, then the list and its signature. The tool never uploads by itself.
