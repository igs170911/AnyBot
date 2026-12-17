//! The runner: calls the tool, times it, notes what drove it, keeps the pictures, writes the report.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use anybot_screen::{Backend, Native, Provision, Screen, native_with, pinned};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::Value;

pub use crate::desk::{
    end, fresh_start, front_pid, id_of, in_the_way, on_desktop, ours, stamp, started_here,
    title_of, window_pids,
};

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
    /// Where the time of the step went, by phase of the tool (microseconds; empty when the step was not run).
    pub phases: Vec<(String, u128)>,
    /// How many times the tool read the screen's elements in the step.
    pub reads: u32,
    pub note: String,
    pub shot: String,
}

pub struct Eval {
    pub name: String,
    pub(crate) tool: Arc<dyn Tool>,
    pub(crate) screen: Screen,
    /// `hand_over_computer`, for a step given to the person (#562).
    pub(crate) hand: Arc<dyn Tool>,
    /// The cards the Bot's questions (and hand-overs) go through.
    pub questions: anybot_tools::Questions,
    pub(crate) setup: Setup,
    pub native: Arc<Native>,
    pub dir: PathBuf,
    pub rows: Vec<Row>,
    pub last: String,
    version: String,
    /// The processes that had windows when the evaluation began: anything else it opened is closed at the end.
    pub(crate) before: std::collections::HashSet<i64>,
    /// Keys and clicks go to the Bot's own desktop (Xvfb), so the person's front window cannot get them.
    pub(crate) own_desk: bool,
}

impl Drop for Eval {
    /// Whatever the run opened and left open (a failed step leaves a dialog) is ended, by its process number:
    /// only the processes this evaluation started, never a window that only appeared meanwhile.
    fn drop(&mut self) {
        let config = root().join("config");
        let mut mine: Vec<i64> = window_pids()
            .difference(&self.before)
            .copied()
            .filter(|pid| started_here(*pid, &config))
            .collect();
        // and what it started that has no window left (a file manager stays running in the background)
        let windowless: Vec<i64> = ours(&config)
            .into_iter()
            .filter(|p| !mine.contains(p))
            .collect();
        mine.extend(windowless);
        end(&mine);
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/computer-eval")
}

impl Eval {
    /// Look as a person does before pressing again; a LibreOffice window that came up late over the one the Bot worked
    /// in is closed first.
    async fn look_and_clear(&mut self, n: usize) {
        let (look_ctx, _stop2) = self.setup.ctx(&format!("s{n}-look"));
        let look = self
            .tool
            .run(serde_json::json!({"action":"screenshot"}), look_ctx)
            .await;
        // a window that came up late over the one the Bot worked in: a person closes it first
        if in_the_way(&look.text) {
            let (esc_ctx, _stop4) = self.setup.ctx(&format!("s{n}-esc"));
            let esc = serde_json::json!({"action":"key","key":"Escape"});
            self.tool.run(esc, esc_ctx).await;
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            let (look_ctx, _stop5) = self.setup.ctx(&format!("s{n}-look2"));
            let again = serde_json::json!({"action":"screenshot"});
            self.tool.run(again, look_ctx).await;
        }
    }

    /// The person's own windows (open before the evaluation began) never get the evaluation's keys or clicks: a ctrl+c
    /// into their terminal stops what runs there. `Some` (a failed row) when one is in front.
    fn not_into_the_persons_window(
        &mut self,
        n: usize,
        label: &str,
        args: &Value,
    ) -> Option<ToolOutput> {
        let presses = !matches!(
            args["action"].as_str(),
            Some("screenshot" | "zoom" | "open_app")
        );
        if self.own_desk || !presses || !front_pid().is_some_and(|p| self.before.contains(&p)) {
            return None;
        }
        eprintln!("{n:02} {label}: skipped, a window of the person is in front");
        self.rows.push(Row {
            n,
            label: label.to_owned(),
            action: args["action"].as_str().unwrap_or("").to_owned(),
            ok: false,
            ms: 0,
            cua: Vec::new(),
            guard_ms: 0,
            press_ms: 0,
            phases: Vec::new(),
            reads: 0,
            note: "not pressed: a window of the person was in front".to_owned(),
            shot: String::new(),
        });
        Some(ToolOutput::error("a window of the person is in front"))
    }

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
        // where Google Chrome stands in for Chromium (open_app falls back to the browser installed): its fresh profile
        // skips the first-run pages (terms, welcome) that would cover the evaluation's page
        let chrome = config.join("google-chrome");
        let _ = std::fs::create_dir_all(&chrome);
        let _ = std::fs::write(chrome.join("First Run"), "");
        // LibreOffice does not ask whether to keep a non-ODF format (see office.rs) and does not open with the Tip of the Day
        let lo = config.join("libreoffice/4/user");
        let _ = std::fs::create_dir_all(&lo);
        let _ = std::fs::write(
            lo.join("registrymodifications.xcu"),
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n",
                "<item oor:path=\"/org.openoffice.Office.Common/Save/Document\"><prop oor:name=\"WarnAlienFormat\" oor:op=\"fuse\"><value>false</value></prop></item>\n",
                "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"ShowTipOfTheDay\" oor:op=\"fuse\"><value>false</value></prop></item>\n",
                "</oor:items>\n"
            ),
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
        let machine = screen.clone();
        let questions = anybot_tools::Questions::default();
        let hand = screen
            .hand_over_tools(
                questions.clone(),
                Arc::new(anybot_tools::NoBrowserPage),
                &check,
            )
            .remove(0);
        eprintln!("presser: {}; report in {}", native.presser(), dir.display());
        Self {
            name: name.to_owned(),
            tool,
            screen: machine,
            hand,
            questions,
            setup: setup("computer-eval", 0).await,
            native,
            dir,
            rows: Vec::new(),
            last: String::new(),
            version,
            before: fresh_start(&root().join("config")),
            own_desk: false,
        }
    }

    /// One call of the tool; `check` says whether what came back is what a person would have got.
    pub async fn step(
        &mut self,
        label: &str,
        args: Value,
        check: impl Fn(&ToolOutput) -> Result<(), String>,
    ) -> ToolOutput {
        self.run_step(label, args, &check, true).await
    }

    /// [`Eval::step`]; with `follow`, a check an action's words cannot show is made on the look that comes next.
    pub(crate) fn run_step<'a>(
        &'a mut self,
        label: &'a str,
        args: Value,
        check: &'a dyn Fn(&ToolOutput) -> Result<(), String>,
        follow: bool,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ToolOutput> + 'a>> {
        Box::pin(self.run_step_inner(label, args, check, follow))
    }

    async fn run_step_inner(
        &mut self,
        label: &str,
        args: Value,
        check: &dyn Fn(&ToolOutput) -> Result<(), String>,
        follow: bool,
    ) -> ToolOutput {
        let n = self.rows.len() + 1;
        if let Some(refused) = self.not_into_the_persons_window(n, label, &args) {
            return refused;
        }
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
            self.look_and_clear(n).await;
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
        let timing = self.screen.last_timing();
        let reads = timing.as_ref().map_or(0, anybot_screen::Timing::reads);
        let phases = crate::scoreboard::micros(timing);
        let verdict = if out.is_error {
            Err(out.text.clone())
        } else {
            check(&out)
        };
        // an action answers in words (#538): what it was for is seen in the look a person takes next
        let look_next = follow && verdict.is_err() && !out.is_error && action != "screenshot";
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
            phases,
            reads,
            note: verdict.err().unwrap_or_else(|| {
                if retried {
                    "looked first and pressed again".to_owned()
                } else {
                    String::new()
                }
            }),
            shot,
        });
        if look_next {
            return self.look_after(n, label, check).await;
        }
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
    /// `needle` may list several spellings split by `|` (the same window has another title on another desktop).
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
                        if want.split('|').any(|w| o.text.contains(w)) {
                            Ok(())
                        } else {
                            Err(format!("no \"{want}\" on the screen yet"))
                        }
                    },
                )
                .await;
            if needle.split('|').any(|w| out.text.contains(w)) {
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
            // LibreOffice's "tip of the day" (or, on a fresh profile, its welcome window) comes up over a document a
            // moment late; a person closes it and goes on
            if in_the_way(&out.text) {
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
