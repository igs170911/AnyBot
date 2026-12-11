//! Baseline scenarios for a real model on the real desktop (M4-31.1): a webmail that needs a login and a wait, the
//! calculator, and the file manager. The prompts and the tool are exactly what the product has today; nothing is helped.
//! Each run adds its line to the scoreboard and to `target/computer-eval/baseline.md` (with the number of model calls).

use std::io::Write;
use std::time::Duration;

use crate::harness::{Eval, root};
use crate::model::{self, Brain, Done, Job};
use crate::{mail, shop};
use anybot_screen::Backend;

fn nobody() -> model::Person {
    model::Person {
        delay: Duration::from_secs(2),
        field: None,
        acts: Vec::new(),
    }
}

/// The number of times the model was called in the run (from the turn's events) and what it finally said.
fn from_events(e: &Eval) -> (usize, String) {
    let text = std::fs::read_to_string(e.dir.join("events.txt")).unwrap_or_default();
    let calls = text
        .lines()
        .filter(|l| l.starts_with("model.call "))
        .count();
    let said = text
        .lines()
        .rev()
        .find(|l| l.starts_with("text.done "))
        .unwrap_or("")
        .to_owned();
    (calls, said)
}

/// Judge, report, and write the run's line in `baseline.md`; `why` is what failed, if anything.
fn conclude(e: &Eval, job: &Job<'_>, brain: Brain, mut r: Done, why: Result<(), String>) {
    let (model_calls, _) = from_events(e);
    if let Err(w) = &why {
        r.passed = false;
        r.ended = format!("{} | check: {w}", r.ended);
    }
    model::finish(e, job, brain.model, &r);
    let line = format!(
        "| {} | {} | {} | {} | {} | {} | {} |\n",
        e.dir
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        job.name,
        brain.model,
        if r.passed { "PASS" } else { "FAIL" },
        model_calls,
        r.ms / 1000,
        why.err()
            .unwrap_or_default()
            .replace('|', "/")
            .replace('\n', " ")
    );
    let file = root().join("baseline.md");
    let fresh = !file.exists();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
    {
        if fresh {
            let _ = f.write_all(b"| run | scenario | model | result | model calls | seconds | why not |\n|---|---|---|---|---|---|---|\n");
        }
        let _ = f.write_all(line.as_bytes());
    }
    assert!(r.passed, "{} did not pass: {}", job.name, r.ended);
}

pub async fn webmail_by(brain: Brain) {
    let mut eval = Eval::start("webmail-model").await;
    let (url, mailbox) = mail::serve();
    // the person signs in once in their own browser (the evaluation's profile), as for the shop
    for _ in 0..3 {
        shop::person_signs_in(&mut eval, &url).await;
        if eval.rows.iter().all(|r| r.ok) {
            break;
        }
        eval.rows.clear();
    }
    assert!(
        eval.rows.iter().all(|r| r.ok),
        "the setup failed (the person could not sign in to the webmail): not the model's doing"
    );
    let job = Job {
        name: "webmail",
        ask: format!(
            "請用這台電腦的瀏覽器打開 {url} 這個信箱（我已經登入了），寄一封信給 bob@example.test，主旨「週會」，內容「明天十點開會」；等他回信後，回他「收到，謝謝」。"
        ),
        person: nobody(),
        done: |_| true,
        max_calls: 60,
    };
    let r = model::drive(&mut eval, &job, brain).await;
    let why = mailbox
        .lock()
        .map_err(|_| "lock".to_owned())
        .and_then(|b| mail::both_sent(&b));
    conclude(&eval, &job, brain, r, why);
}

pub async fn calc_by(brain: Brain) {
    let mut eval = Eval::start("calc-model").await;
    let job = Job {
        name: "calc",
        ask: "請打開這台電腦的計算機，算出 1234*56 等於多少，然後告訴我答案。".to_owned(),
        person: nobody(),
        done: |_| true,
        max_calls: 40,
    };
    let r = model::drive(&mut eval, &job, brain).await;
    let (_, said) = from_events(&eval);
    let last = eval.native.shot().await;
    // omacalc's display is not an element: the last screen is kept to look at (Grok answered 69104 and was failed
    // only because the check could not read it, 12-11)
    if let Ok(s) = &last {
        let _ = std::fs::write(eval.dir.join("last-screen.png"), s.frame.to_png());
    }
    let shown = last
        .map(|s| s.elements.iter().any(|el| el.name.contains("69104")))
        .unwrap_or(false);
    let why = if !said.contains("69104") {
        Err("the final answer has no 69104".to_owned())
    } else if !shown {
        Err("the calculator does not show 69104".to_owned())
    } else {
        Ok(())
    };
    conclude(&eval, &job, brain, r, why);
}

pub async fn files_by(brain: Brain) {
    let mut eval = Eval::start("files-model").await;
    let dir = eval.dir.join("scratch");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("a.txt"), "a note\n");
    let job = Job {
        name: "files",
        ask: format!(
            "請用檔案管理員打開資料夾 {}，在裡面建一個資料夾叫「報告」，再把 a.txt 改名成 b.txt。",
            dir.display()
        ),
        person: nobody(),
        done: |_| true,
        max_calls: 50,
    };
    let r = model::drive(&mut eval, &job, brain).await;
    let why = if !dir.join("報告").is_dir() {
        Err("no folder 報告".to_owned())
    } else if dir.join("a.txt").exists() || !dir.join("b.txt").is_file() {
        Err(format!(
            "a.txt exists: {}, b.txt exists: {}",
            dir.join("a.txt").exists(),
            dir.join("b.txt").exists()
        ))
    } else {
        Ok(())
    };
    conclude(&eval, &job, brain, r, why);
}
