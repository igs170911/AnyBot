//! The runner: calls the tool, times it, notes what drove it, keeps the pictures, writes the report.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use anybot_screen::{Backend, Native, Provision, Screen, native_with, pinned};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::Value;

pub struct Row {
    pub n: usize,
    pub label: String,
    pub action: String,
    pub ok: bool,
    pub ms: u128,
    pub cua: Vec<(String, u64)>,
    /// Milliseconds spent checking the mouse before an action, and pressing.
    pub guard_ms: u64,
    pub press_ms: u64,
    pub note: String,
    pub shot: String,
}

pub struct Eval {
    pub name: String,
    tool: Arc<dyn Tool>,
    /// `hand_over_computer`, for a step given to the person (#562).
    hand: Arc<dyn Tool>,
    setup: Setup,
    pub native: Arc<Native>,
    pub dir: PathBuf,
    pub rows: Vec<Row>,
    pub last: String,
    version: String,
    /// The processes that had windows when the evaluation began: anything else it opened is closed at the end.
    before: std::collections::HashSet<i64>,
}

/// `hyprctl` for the running Hyprland, even from a shell that does not say which one it is.
pub fn hyprctl() -> std::process::Command {
    let mut c = std::process::Command::new("hyprctl");
    let uid =
        std::fs::metadata("/proc/self").map_or(0, |m| std::os::unix::fs::MetadataExt::uid(&m));
    let runtime = format!("/run/user/{uid}");
    let names: Vec<String> = std::fs::read_dir(format!("{runtime}/hypr"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    if let [one] = names.as_slice() {
        c.env("XDG_RUNTIME_DIR", &runtime)
            .env("HYPRLAND_INSTANCE_SIGNATURE", one);
    }
    c
}

/// The processes that own a window on the desktop now (Hyprland).
fn window_pids() -> std::collections::HashSet<i64> {
    let out = hyprctl()
        .args(["-j", "clients"])
        .output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    let list: Vec<Value> = serde_json::from_slice(&out).unwrap_or_default();
    list.iter().filter_map(|c| c["pid"].as_i64()).collect()
}

/// Whether the process `pid` was started by this evaluation: every program it opens gets the evaluation's own
/// settings folder in `XDG_CONFIG_HOME` and starts in this crate's folder (Chromium writes over its environment, so
/// the folder is what is left of it), so a window someone else opened meanwhile is never taken for one of ours.
fn started_here(pid: i64, config: &Path) -> bool {
    let want = format!("XDG_CONFIG_HOME={}", config.display());
    let env = std::fs::read(format!("/proc/{pid}/environ"))
        .is_ok_and(|env| env.split(|b| *b == 0).any(|v| v == want.as_bytes()));
    let here = std::fs::read_link(format!("/proc/{pid}/cwd"))
        .ok()
        .zip(Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().ok())
        .is_some_and(|(cwd, crate_dir)| cwd == crate_dir);
    env || here
}

impl Drop for Eval {
    /// Whatever the run opened and left open (a failed step leaves a dialog) is ended, by its process number:
    /// only the processes this evaluation started, never a window that only appeared meanwhile.
    fn drop(&mut self) {
        let config = root().join("config");
        let mine = |before: &std::collections::HashSet<i64>| -> Vec<i64> {
            window_pids()
                .difference(before)
                .copied()
                .filter(|pid| started_here(*pid, &config))
                .collect()
        };
        for pid in mine(&self.before) {
            let _ = std::process::Command::new("kill")
                .arg(pid.to_string())
                .status();
        }
        // a program with a "save changes?" question ignores a polite end: its windows must not stay for the next run
        std::thread::sleep(std::time::Duration::from_millis(1500));
        for pid in mine(&self.before) {
            let _ = std::process::Command::new("kill")
                .args(["-9", &pid.to_string()])
                .status();
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/computer-eval")
}

pub fn stamp() -> String {
    let out = std::process::Command::new("date")
        .arg("+%m%d-%H%M%S")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    out.unwrap_or_else(|_| "now".to_owned())
}

/// The number `[n]` of the first listed element whose line has `needle`.
pub fn id_of(text: &str, needle: &str) -> Option<i64> {
    text.lines()
        .filter(|l| l.starts_with('['))
        .find(|l| l.contains(needle))
        .and_then(|l| l.trim_start_matches('[').split(']').next())
        .and_then(|n| n.parse().ok())
}

/// The window title in the header line of a report.
pub fn title_of(text: &str) -> String {
    text.lines()
        .find(|l| l.contains(" 截圖 "))
        .and_then(|l| l.split_once('（'))
        .and_then(|(_, rest)| rest.rsplit_once('）'))
        .map(|(t, _)| t.to_owned())
        .unwrap_or_default()
}

impl Eval {
    pub async fn start(name: &str) -> Self {
        let dir = root().join(format!("{}-{name}", stamp()));
        let _ = std::fs::create_dir_all(&dir);
        let data = root().join("data");
        let exe = Provision::new(data.join("tools"), None, pinned())
            .ensure()
            .await
            .unwrap_or_else(|e| unreachable!("driver: {e:?}"));
        // the programs it starts keep their settings (LibreOffice's recovery list, Chromium's profile) in a folder of this evaluation, not the person's
        let config = root().join("config");
        let _ = std::fs::remove_dir_all(&config);
        let _ = std::fs::create_dir_all(&config);
        // Chromium reads its command line flags from the person's config, and without Wayland it runs as an X11 program
        // that our keyboard cannot type into; the person's other flags (the keyring, extensions) are left out
        let _ = std::fs::write(
            config.join("chromium-flags.conf"),
            "--ozone-platform=wayland\n--ozone-platform-hint=wayland\n--password-store=basic\n",
        );
        let version = std::process::Command::new(&exe)
            .arg("--version")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        let native = Arc::new(
            native_with(
                exe,
                vec![("XDG_CONFIG_HOME".to_owned(), config.display().to_string())],
            )
            .unwrap_or_else(|e| unreachable!("desktop: {e:?}")),
        );
        let backend: Arc<dyn Backend> = native.clone();
        let screen = Screen::new(backend, Arc::new(AllowAll));
        let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
        let tool = screen.tools(&check).remove(0);
        let hand = screen
            .hand_over_tools(anybot_tools::Questions::default(), &check)
            .remove(0);
        eprintln!("presser: {}; report in {}", native.presser(), dir.display());
        Self {
            name: name.to_owned(),
            tool,
            hand,
            setup: setup("computer-eval", 0).await,
            native,
            dir,
            rows: Vec::new(),
            last: String::new(),
            version,
            before: window_pids(),
        }
    }

    /// One call of the tool; `check` says whether what came back is what a person would have got.
    pub async fn step(
        &mut self,
        label: &str,
        args: Value,
        check: impl Fn(&ToolOutput) -> Result<(), String>,
    ) -> ToolOutput {
        let n = self.rows.len() + 1;
        let (ctx, _stop) = self.setup.ctx(&format!("s{n}"));
        let before = SystemTime::now();
        let action = args["action"].as_str().unwrap_or("").to_owned();
        self.native.driver().take_calls();
        self.native.take_pressed();
        let t = Instant::now();
        // a step with `"hand_over": true` is a call of `hand_over_computer`
        let tool = if args["hand_over"] == true {
            self.hand.clone()
        } else {
            self.tool.clone()
        };
        let mut out = tool.run(args.clone(), ctx).await;
        let mut retried = false;
        // the tool does not press into another program than the one it last saw (FR-scr-6) and says to look first; a window
        // that was still closing makes it so, and a person looks and goes on
        if out.is_error && out.text.contains("先 screenshot") {
            let (look_ctx, _stop2) = self.setup.ctx(&format!("s{n}-look"));
            self.tool
                .run(serde_json::json!({"action":"screenshot"}), look_ctx)
                .await;
            let (again_ctx, _stop3) = self.setup.ctx(&format!("s{n}-again"));
            out = self.tool.run(args, again_ctx).await;
            retried = true;
        }
        let ms = t.elapsed().as_millis();
        let calls = self.native.driver().take_calls();
        let (guard_ms, press_ms) = self
            .native
            .take_pressed()
            .iter()
            .fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
        let verdict = if out.is_error {
            Err(out.text.clone())
        } else {
            check(&out)
        };
        let _ = std::fs::write(self.dir.join(format!("{n:02}.txt")), &out.text);
        let shot = self.keep_picture(n, label, before);
        eprintln!("{n:02} {label}: {} ({ms} ms)", verdict.is_ok());
        self.last.clone_from(&out.text);
        self.rows.push(Row {
            n,
            label: label.to_owned(),
            action,
            ok: verdict.is_ok(),
            ms,
            cua: calls,
            guard_ms,
            press_ms,
            note: verdict.err().unwrap_or_else(|| {
                if retried {
                    "looked first and pressed again".to_owned()
                } else {
                    String::new()
                }
            }),
            shot,
        });
        out
    }

    /// Say whether the last step really did what it was for (a file on disk, say), with a note.
    pub fn mark_last(&mut self, ok: bool, note: &str) {
        eprintln!("{note}");
        if let Some(r) = self.rows.last_mut() {
            r.ok = ok;
            r.note = note.to_owned();
        }
    }

    /// Look until the screen's text has `needle` (a program, a title, an element), up to `secs`; a slow program is waited for like a person would.
    pub async fn wait_for(&mut self, label: &str, needle: &str, secs: u64) -> ToolOutput {
        let end = Instant::now() + std::time::Duration::from_secs(secs);
        let first_row = self.rows.len();
        loop {
            let want = needle.to_owned();
            let out = self
                .step(
                    label,
                    serde_json::json!({"action":"screenshot"}),
                    move |o| {
                        if o.text.contains(&want) {
                            Ok(())
                        } else {
                            Err(format!("no \"{want}\" on the screen yet"))
                        }
                    },
                )
                .await;
            if out.text.contains(needle) {
                // the looks before it only waited: they are not failures
                for r in self.rows.iter_mut().skip(first_row) {
                    r.ok = true;
                    r.note = "waited".to_owned();
                }
                return out;
            }
            if Instant::now() >= end {
                return out;
            }
            // LibreOffice's "tip of the day" comes up over a document on a fresh profile; a person closes it and goes on
            if out.text.contains("Show tips on startup") {
                let key = serde_json::json!({"action":"key","key":"Escape"});
                self.step("close the tip of the day", key, |_| Ok(())).await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    }

    /// Click the element of the last look whose line has `needle`, by its number; looks first when it is not there.
    pub async fn click_text(&mut self, label: &str, needle: &str, right: bool) -> ToolOutput {
        if id_of(&self.last, needle).is_none() {
            self.step("look", serde_json::json!({"action":"screenshot"}), |_| {
                Ok(())
            })
            .await;
        }
        let id = id_of(&self.last, needle);
        let args = match id {
            Some(id) => {
                serde_json::json!({"action":"click","id":id,"button": if right {"right"} else {"left"}})
            }
            None => {
                serde_json::json!({"action":"click","name":needle,"button": if right {"right"} else {"left"}})
            }
        };
        self.step(label, args, |_| Ok(())).await
    }

    /// The picture the tool stored for this step, copied next to the report.
    fn keep_picture(&self, n: usize, label: &str, since: SystemTime) -> String {
        let folder = self.setup.db.files_folder();
        let name = format!("{n:02}-{}.png", label.replace([' ', '/'], "-"));
        let newest = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|m| m >= since)
            })
            .map(|e| e.path())
            .find(|p| p.is_file());
        match newest {
            Some(p) if std::fs::copy(&p, self.dir.join(&name)).is_ok() => name,
            _ => String::new(),
        }
    }

    /// Who does an action: nothing for a look, cua-driver for `open_app`, else our own input.
    fn pressed_by(&self, action: &str) -> String {
        match action {
            "screenshot" | "zoom" => "-".to_owned(),
            "open_app" => "cua (launch_app)".to_owned(),
            _ => self.native.presser().to_owned(),
        }
    }

    /// The most milliseconds a step of this action should take on an idle desktop (#533); `None` for no target.
    fn target(action: &str) -> Option<u128> {
        match action {
            "click" | "key" | "scroll" | "drag" => Some(600),
            "type" => Some(1500),
            "screenshot" | "zoom" => Some(400),
            _ => None,
        }
    }

    /// The table of steps and, per kind of action, how many there were, the middle and the slowest time.
    pub fn finish(&self) {
        let mut md = format!("# Computer evaluation: {}\n\n", self.name);
        md.push_str(&format!(
            "Seeing (screenshot, windows, element list) is cua-driver `{}`. Pressing (pointer, keys, typing) is our own `{}` input; only `open_app` goes to cua-driver (`launch_app`). Times are milliseconds: `ms` is the whole step, `cua` the time inside driver calls, `guard` the check that nobody else moves the mouse, `press` our own input, `rest` is what is left (our own work, waiting for the picture to settle).\n\n",
            self.version,
            self.native.presser()
        ));
        md.push_str("| # | step | action | pressed by | ok | ms | target | cua | guard | press | rest | cua-driver calls | note | picture |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        for r in &self.rows {
            let cua: u64 = r.cua.iter().map(|c| c.1).sum();
            let rest = (r.ms as i128 - i128::from(cua + r.guard_ms + r.press_ms)).max(0);
            let calls: Vec<String> = r.cua.iter().map(|c| format!("{} {}", c.0, c.1)).collect();
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                r.n,
                r.label,
                r.action,
                self.pressed_by(&r.action),
                if r.ok { "yes" } else { "NO" },
                r.ms,
                Self::target(&r.action).map_or(String::new(), |t| t.to_string()),
                cua,
                r.guard_ms,
                r.press_ms,
                rest,
                calls.join(", "),
                r.note.replace('\n', " ").replace('|', "/"),
                r.shot
            ));
        }
        md.push_str("\n| action | steps | median ms | slowest ms | target | over target |\n|---|---|---|---|---|---|\n");
        let mut kinds: Vec<&str> = self.rows.iter().map(|r| r.action.as_str()).collect();
        kinds.sort_unstable();
        kinds.dedup();
        for k in kinds {
            let mut ms: Vec<u128> = self
                .rows
                .iter()
                .filter(|r| r.action == k)
                .map(|r| r.ms)
                .collect();
            ms.sort_unstable();
            let target = Self::target(k);
            let over = target.map_or(0, |t| ms.iter().filter(|m| **m > t).count());
            md.push_str(&format!(
                "| {k} | {} | {} | {} | {} | {over} |\n",
                ms.len(),
                ms[ms.len() / 2],
                ms[ms.len() - 1],
                target.map_or(String::new(), |t| t.to_string()),
            ));
        }
        let passed = self.rows.iter().filter(|r| r.ok).count();
        md.push_str(&format!(
            "\n{passed} of {} steps worked.\n",
            self.rows.len()
        ));
        let _ = std::fs::write(self.dir.join("report.md"), md);
        let at = self
            .dir
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        crate::scoreboard::record(
            &root(),
            &crate::scoreboard::of_rows(&self.name, &at, &self.rows),
        );
        // a step that failed fails the evaluation (#533): "test result: ok" must mean it all worked
        let failed: Vec<String> = self
            .rows
            .iter()
            .filter(|r| !r.ok)
            .map(|r| format!("{} {} ({})", r.n, r.label, r.note))
            .collect();
        assert!(failed.is_empty(), "steps that failed: {failed:?}");
    }
}
