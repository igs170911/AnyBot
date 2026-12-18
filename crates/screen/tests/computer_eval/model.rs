//! A real model as the Bot's brain (#585): the same `computer` tool on the real desktop, but the steps are chosen by a
//! model (husky, an OpenAI-compatible vLLM, which takes no pictures: it works from the words the tool gives back)
//! through a real turn of the agent, the path a person's message takes. Nothing here scripts a step. The person is the
//! only thing played: when the Bot hands a step over, the harness does it on the same desktop a moment later.
//!
//! A second brain, Grok (xAI, OpenAI-compatible, takes pictures), is run the same way: the turn attaches the screenshots
//! for it, which the agent leaves out for husky. The address and the key are read from `~/.config/anybot-dev/<name>.url` and
//! `<name>.key` (`husky`, `xai`) and are never printed.

use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anybot_agent::{Agent, Gateway, SendMode};
use anybot_provider::{Backoff, ErrorKind, Event, OpenAi, ProviderError, Request, Timeouts};
use anybot_screen::{Act, Backend, Native};
use anybot_store::{BotModel, NewProvider};
use anybot_tools::test_support::AllowAll;
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput, Toolbox};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::harness::{Eval, Row, front_pid, root, title_of};

/// The model service that decides, from the files in `~/.config/anybot-dev`.
struct Husky {
    url: String,
    key: String,
}

impl Husky {
    fn load(files: &str) -> Self {
        let dir = std::env::home_dir()
            .unwrap_or_default()
            .join(".config/anybot-dev");
        let read = |name: String| {
            std::fs::read_to_string(dir.join(&name))
                .unwrap_or_else(|_| {
                    unreachable!("{files} is not set up: {name} is missing in ~/.config/anybot-dev")
                })
                .trim()
                .to_owned()
        };
        Self {
            url: read(format!("{files}.url")),
            key: read(format!("{files}.key")),
        }
    }

    fn client(&self) -> Result<OpenAi, ProviderError> {
        OpenAi::new(
            &self.url,
            Some(self.key.clone()),
            Timeouts::default(),
            Backoff::default(),
        )
    }
}

impl Gateway for Husky {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        Box::pin(async move { Ok(self.client()?.chat(&req)) })
    }
}

/// One tool call the model made.
pub struct Call {
    pub tool: String,
    pub args: String,
    pub ok: bool,
    pub ms: u128,
    pub text: String,
}

type Log = Arc<Mutex<Vec<Call>>>;

/// What the person does on the desktop when the Bot hands a step over: after `delay`, these.
#[derive(Clone)]
pub struct Person {
    pub delay: Duration,
    /// The field the person clicks into and empties first (select all), as a person does, by the text on it.
    pub field: Option<&'static str>,
    pub acts: Vec<Act>,
}

/// Click into the field named `name` and select what is in it, so what the person types replaces it.
async fn into_field(native: &Native, name: &str) {
    let Ok(shot) = native.shot().await else {
        return;
    };
    let Some(e) = shot.elements.iter().find(|e| e.name == name) else {
        return;
    };
    let click = Act::Click {
        at: e.rect.center(),
        element: None,
        right: false,
        double: false,
        mods: Vec::new(),
    };
    let _ = native.act_by_person(click).await;
    let all = Act::Key {
        combo: "ctrl+a".to_owned(),
    };
    let _ = native.act_by_person(all).await;
}

/// A tool with its calls written down; the person's windows are never pressed into (as in the scripted runs), and a
/// hand-over is answered by the person.
struct Watched {
    inner: Arc<dyn Tool>,
    log: Log,
    before: HashSet<i64>,
    native: Arc<Native>,
    person: Option<Person>,
    questions: anybot_tools::Questions,
}

impl Tool for Watched {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn description(&self) -> &str {
        self.inner.description()
    }

    fn notes(&self) -> &[anybot_tools::Note] {
        self.inner.notes()
    }

    fn schema(&self) -> Value {
        self.inner.schema()
    }

    fn category(&self) -> Option<&str> {
        self.inner.category()
    }

    fn kind(&self) -> Option<&'static str> {
        self.inner.kind()
    }

    fn ready(&self) -> bool {
        self.inner.ready()
    }

    fn one_at_a_time(&self) -> bool {
        self.inner.one_at_a_time()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.inner.items_field(args)
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let t = Instant::now();
            let action = args["action"].as_str().unwrap_or("");
            let presses = self.inner.name() == "computer"
                && !matches!(action, "screenshot" | "zoom" | "open_app");
            let person_in_front = front_pid().is_some_and(|p| self.before.contains(&p));
            let out = if presses && person_in_front {
                ToolOutput::error("a window of the person is in front".to_owned())
            } else {
                if let Some(p) = self.person.clone() {
                    let native = self.native.clone();
                    let (questions, thread) = (self.questions.clone(), ctx.thread_id);
                    tokio::spawn(async move {
                        tokio::time::sleep(p.delay).await;
                        if let Some(name) = p.field {
                            into_field(&native, name).await;
                        }
                        for act in p.acts {
                            let _ = native.act_by_person(act).await;
                        }
                        // a person who has done it also presses the card's button, if the card is still there
                        tokio::time::sleep(Duration::from_secs(4)).await;
                        questions.answer(thread, "我完成了".to_owned());
                    });
                }
                self.inner.run(args.clone(), ctx).await
            };
            let call = Call {
                tool: self.inner.name().to_owned(),
                args: args.to_string(),
                ok: !out.is_error,
                ms: t.elapsed().as_millis(),
                text: out.text.clone(),
            };
            if let Ok(mut log) = self.log.lock() {
                log.push(call);
            }
            out
        })
    }
}

/// One scenario for the model.
pub struct Job<'a> {
    pub name: &'a str,
    /// What the person says to the Bot.
    pub ask: String,
    /// What the person does when a step is handed over.
    pub person: Person,
    /// Whether the window's title, in a look after the Bot is done, shows the job was done.
    pub done: fn(&str) -> bool,
    /// The most tool calls before the Bot is stopped (a paid model must not loop).
    pub max_calls: usize,
}

/// The brain of a run: the files of its address and key, and the model's name.
#[derive(Clone, Copy)]
pub struct Brain {
    pub files: &'static str,
    pub model: &'static str,
}

/// What came of a run.
pub struct Done {
    pub passed: bool,
    pub calls: Vec<Call>,
    pub ms: u128,
    pub ended: String,
}

/// How long a job may take before the Bot is stopped.
const LIMIT: Duration = Duration::from_secs(300);

async fn wait_for_end(
    agent: &Agent,
    db: &anybot_store::Db,
    thread: i64,
    log: &Log,
    cap: usize,
) -> bool {
    let end = Instant::now() + LIMIT;
    loop {
        let events = db.thread_history(thread).await.unwrap_or_default();
        if events.iter().any(|e| e.data.kind == "turn.ended") {
            return true;
        }
        let calls = log.lock().map_or(0, |l| l.len());
        if Instant::now() >= end || calls >= cap {
            agent.stop(thread);
            return false;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Ask the model for its list: a clear failure, not a hang, when it cannot be reached.
async fn check_reachable(husky: &Husky, model: &str) {
    let client = husky
        .client()
        .unwrap_or_else(|_| unreachable!("the address is not usable"));
    let models = client.list_models().await.unwrap_or_else(|e| {
        unreachable!(
            "the model service cannot be reached ({:?}); it is not mocked",
            e.kind
        )
    });
    assert!(
        models.iter().any(|m| m == model),
        "the service has no model {model}: {models:?}"
    );
    let _ = ErrorKind::Other;
}

/// Write the turn's events next to the report (cut short); what the last `turn.ended` said.
fn keep_events(dir: &std::path::Path, events: &[anybot_store::Event]) -> String {
    let dump: Vec<String> = events
        .iter()
        .map(|ev| {
            let body: String = ev.data.body.chars().take(1500).collect();
            format!("{} {}", ev.data.kind, body)
        })
        .collect();
    let _ = std::fs::write(dir.join("events.txt"), dump.join("\n"));
    events
        .iter()
        .rev()
        .find(|ev| ev.data.kind == "turn.ended")
        .map_or_else(
            || "no turn.ended: stopped at the limit".to_owned(),
            |ev| ev.data.body.clone(),
        )
}

/// Run a real turn: the model gets `job.ask` and the two screen tools.
pub async fn drive(e: &mut Eval, job: &Job<'_>, brain: Brain) -> Done {
    let model = brain.model;
    let husky = Husky::load(brain.files);
    check_reachable(&husky, model).await;
    let db = e.setup.db.clone();
    let provider = db
        .add_provider(NewProvider::api(brain.files, "openai", &husky.url))
        .await
        .unwrap_or_else(|_| unreachable!("provider row"));
    let models = vec![BotModel {
        rank: 0,
        provider_id: provider.id,
        model: model.to_owned(),
        thinking: "auto".to_owned(),
    }];
    db.set_bot_models(e.setup.bot, models)
        .await
        .unwrap_or_else(|_| unreachable!("models"));
    let log: Log = Log::default();
    let watch = |inner: &Arc<dyn Tool>, person: Option<Person>| -> Arc<dyn Tool> {
        Arc::new(Watched {
            inner: inner.clone(),
            log: log.clone(),
            before: e.before.clone(),
            native: e.native.clone(),
            person,
            questions: e.questions.clone(),
        })
    };
    let tools = Toolbox::empty()
        .with_gate(Arc::new(AllowAll))
        .with_questions(e.questions.clone())
        .with_tools([
            watch(&e.tool, None),
            watch(&e.hand, Some(job.person.clone())),
        ]);
    let agent = Agent::with_toolbox(db.clone(), Arc::new(husky), tools);
    let t = Instant::now();
    let sent = agent
        .send(
            e.setup.thread,
            "c1".to_owned(),
            job.ask.clone(),
            SendMode::Queue,
        )
        .await;
    assert!(sent.is_ok(), "the message was not accepted");
    let ended = wait_for_end(&agent, &db, e.setup.thread, &log, job.max_calls).await;
    let ms = t.elapsed().as_millis();
    let events = db.thread_history(e.setup.thread).await.unwrap_or_default();
    let end = keep_events(&e.dir, &events);
    let ended_text = if ended {
        end
    } else {
        "stopped at the time or call limit".to_owned()
    };
    // a person looks at the screen afterwards to see whether it is done
    let (ctx, _stop) = e.setup.ctx("final-look");
    let look = e
        .tool
        .run(serde_json::json!({"action":"screenshot"}), ctx)
        .await;
    let passed = ended && (job.done)(&title_of(&look.text));
    let calls = std::mem::take(&mut *log.lock().unwrap_or_else(|p| p.into_inner()));
    Done {
        passed,
        calls,
        ms,
        ended: ended_text,
    }
}

/// The report and the scoreboard line of a run; `person` is how many steps the person did.
pub fn finish(e: &Eval, job: &Job<'_>, model: &str, r: &Done) {
    let mut md = format!(
        "# {} driven by {model}\n\nResult: {}. {} tool calls in {} ms. The turn ended: {}\n\n| # | tool | args | ok | ms | answer |\n|---|---|---|---|---|---|\n",
        job.name,
        if r.passed { "DONE" } else { "NOT DONE" },
        r.calls.len(),
        r.ms,
        r.ended.replace('\n', " ")
    );
    for (i, c) in r.calls.iter().enumerate() {
        let short = |s: &str, n: usize| {
            s.chars()
                .take(n)
                .collect::<String>()
                .replace(['\n', '|'], " ")
        };
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            i + 1,
            c.tool,
            short(&c.args, 220),
            if c.ok { "yes" } else { "NO" },
            c.ms,
            short(&c.text, 160)
        ));
    }
    let _ = std::fs::write(e.dir.join("report.md"), md);
    let rows: Vec<Row> = r
        .calls
        .iter()
        .enumerate()
        .map(|(i, c)| Row {
            n: i + 1,
            label: c.tool.clone(),
            action: if c.tool == "computer" {
                "tool"
            } else {
                "person"
            }
            .to_owned(),
            ok: c.ok,
            ms: c.ms,
            cua: Vec::new(),
            guard_ms: 0,
            press_ms: 0,
            phases: Vec::new(),
            reads: 0,
            note: String::new(),
            shot: String::new(),
        })
        .collect();
    let at = e
        .dir
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut run = crate::scoreboard::of_rows(job.name, &at, &rows);
    run.brain = model.to_owned();
    run.passed = r.passed;
    run.person = r
        .calls
        .iter()
        .filter(|c| c.tool == "hand_over_computer")
        .count();
    run.steps = r.calls.len();
    run.ok_steps = r.calls.iter().filter(|c| c.ok).count();
    run.tool_calls = r.calls.len();
    run.total_ms = r.ms;
    crate::scoreboard::record(&root(), &run);
    eprintln!(
        "{} by {model}: {} ({} calls, {} ms)",
        job.name,
        if r.passed { "done" } else { "NOT done" },
        r.calls.len(),
        r.ms
    );
}
