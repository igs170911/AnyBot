//! The runner: calls the tool, times it, notes what drove it, keeps the pictures, writes the report.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use anybot_screen::{Backend, Native, Provision, Screen, native_here, pinned};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::Value;

pub struct Row {
    pub n: usize,
    pub label: String,
    pub action: String,
    pub ok: bool,
    pub ms: u128,
    pub cua: Vec<String>,
    pub note: String,
    pub shot: String,
}

pub struct Eval {
    tool: Arc<dyn Tool>,
    setup: Setup,
    pub native: Arc<Native>,
    pub dir: PathBuf,
    pub rows: Vec<Row>,
    pub last: String,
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
    pub async fn start() -> Self {
        let dir = root().join(stamp());
        let _ = std::fs::create_dir_all(&dir);
        let data = root().join("data");
        let exe = Provision::new(data.join("tools"), None, pinned())
            .ensure()
            .await
            .unwrap_or_else(|e| unreachable!("driver: {e:?}"));
        let native = Arc::new(native_here(exe).unwrap_or_else(|e| unreachable!("desktop: {e:?}")));
        let backend: Arc<dyn Backend> = native.clone();
        let screen = Screen::new(backend, Arc::new(AllowAll));
        let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
        let tool = screen.tools(&check).remove(0);
        eprintln!("presser: {}; report in {}", native.presser(), dir.display());
        Self {
            tool,
            setup: setup("computer-eval", 0).await,
            native,
            dir,
            rows: Vec::new(),
            last: String::new(),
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
        let t = Instant::now();
        let out = self.tool.run(args, ctx).await;
        let ms = t.elapsed().as_millis();
        let mut calls = self.native.driver().take_calls();
        calls.dedup();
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
            note: verdict.err().unwrap_or_default(),
            shot,
        });
        out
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

    pub fn finish(&self) {
        let mut md = String::from("# Computer evaluation\n\n");
        md.push_str(&format!(
            "Pointer and keys pressed by: `{}`. Seeing (screenshot, windows, element list) by cua-driver.\n\n",
            self.native.presser()
        ));
        md.push_str("| # | step | action | ok | ms | cua-driver calls | note | picture |\n|---|---|---|---|---|---|---|---|\n");
        for r in &self.rows {
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                r.n,
                r.label,
                r.action,
                if r.ok { "yes" } else { "NO" },
                r.ms,
                r.cua.join(", "),
                r.note.replace('\n', " ").replace('|', "/"),
                r.shot
            ));
        }
        let passed = self.rows.iter().filter(|r| r.ok).count();
        md.push_str(&format!(
            "\n{passed} of {} steps worked.\n",
            self.rows.len()
        ));
        let _ = std::fs::write(self.dir.join("report.md"), md);
    }
}
