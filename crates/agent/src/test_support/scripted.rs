//! A model that answers by a rule (a closure over the request) and tools
//! that count their runs, for the tests of the loop.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_provider::{DoneReason, ErrorKind, Event, Part, ProviderError, Request, Role};
use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc};

use crate::Gateway;
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};

/// What the model does with one request.
#[derive(Clone, Default)]
pub struct Reply {
    pub events: Vec<Event>,
    /// Wait this long before the first event.
    pub delay: Duration,
    /// Wait for this before the first event (the test says when the model goes on).
    pub hold: Option<Arc<Notify>>,
    /// Send the events, then never end.
    pub hang: bool,
    /// What an external agent asks of the loop before the events are sent.
    pub host: Vec<Ask>,
}

/// One thing an external agent asks of the loop.
#[derive(Clone)]
pub enum Ask {
    /// Think for so many milliseconds: what comes after is another message.
    Think(u64),
    /// A tool over MCP.
    Tool(&'static str, Value),
    /// A permission question: the tool name and its arguments.
    Permission(&'static str, Value),
    /// An action taken without asking.
    Acted(&'static str),
    /// Like `Acted`, on a file in the agent's own working folder.
    ActedOwn(&'static str),
    /// A permission question; when the loop allows it, the agent reports the
    /// call's result (`true` when it completed).
    Settled(&'static str, Value, bool),
    /// Like `Settled` for an `edit_file` call, with the file the agent says it changed.
    Edited(Value, bool, anybot_provider::FileEdit),
}

impl Reply {
    pub fn text(t: &str) -> Self {
        Self {
            events: vec![
                Event::TextDelta { text: t.into() },
                Event::Usage {
                    input: 10,
                    output: 5,
                    cache_read: 0,
                    cache_write: 0,
                },
                Event::Done {
                    reason: DoneReason::Stop,
                },
            ],
            ..Self::default()
        }
    }

    /// Ask for tools: `(id, name, args)` each.
    pub fn calls(calls: &[(&str, &str, Value)]) -> Self {
        let mut events: Vec<Event> = calls
            .iter()
            .map(|(id, name, args)| Event::ToolCall {
                id: (*id).into(),
                name: (*name).into(),
                args_json: args.to_string(),
            })
            .collect();
        events.push(Event::Done {
            reason: DoneReason::ToolCalls,
        });
        Self {
            events,
            ..Self::default()
        }
    }

    /// A summary that starts with `head` and is long enough to be taken.
    pub fn summary(head: &str) -> Self {
        Self::text(&format!("{head}\n{}", ".".repeat(500)))
    }

    pub fn fail(kind: ErrorKind) -> Self {
        Self {
            events: vec![Event::error(ProviderError::new(kind))],
            ..Self::default()
        }
    }

    /// Say `t` before whatever else this reply does.
    #[must_use]
    pub fn with_text(mut self, t: &str) -> Self {
        self.events.insert(0, Event::TextDelta { text: t.into() });
        self
    }

    /// Before answering, the agent asks the loop these things in order.
    #[must_use]
    pub fn asking(mut self, host: Vec<Ask>) -> Self {
        self.host = host;
        self
    }

    /// Answer only once the test says so (`notify_one`).
    #[must_use]
    pub fn held(mut self, go: &Arc<Notify>) -> Self {
        self.hold = Some(go.clone());
        self
    }

    #[must_use]
    pub fn after(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }
}

type Rule = dyn Fn(&Request) -> Reply + Send + Sync;

/// The gateway: every request is kept, the rule answers.
pub struct Scripted {
    rule: Box<Rule>,
    pub seen: Mutex<Vec<Request>>,
    /// What the loop answered the agent: `tool:<text>:<is_error>`,
    /// `permission:<allowed>`, `acted:<go on>`.
    pub host_log: Arc<Mutex<Vec<String>>>,
}

impl Scripted {
    pub fn new(rule: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            rule: Box::new(rule),
            seen: Mutex::new(Vec::new()),
            host_log: Arc::default(),
        })
    }

    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }

    /// Requests that are not summaries or stuck analyses.
    pub fn steps(&self) -> Vec<Request> {
        self.requests()
            .into_iter()
            .filter(|r| !is_aside(r))
            .collect()
    }
}

pub fn is_summary(r: &Request) -> bool {
    let first = r
        .messages
        .first()
        .map(anybot_provider::Message::text_joined)
        .unwrap_or_default();
    first.starts_with("【摘要】")
}

/// The question a rule asks the model about an answer (a check, answered by the test's rule).
pub fn is_check(r: &Request) -> bool {
    r.messages
        .first()
        .is_some_and(|m| m.text_joined().contains("YES"))
}

/// The independent check of a goal or of /check (its system prompt starts with 【驗收】).
pub fn is_verify(r: &Request) -> bool {
    r.messages
        .first()
        .is_some_and(|m| m.role == Role::System && m.text_joined().starts_with("【驗收】"))
}

/// A title, a summary request, the stuck analysis or the check of a goal, not a step of the loop.
pub fn is_aside(r: &Request) -> bool {
    if r.max_tokens.is_some() || is_verify(r) {
        return true;
    }
    let first = r
        .messages
        .first()
        .map(anybot_provider::Message::text_joined)
        .unwrap_or_default();
    let last = r
        .messages
        .last()
        .map(anybot_provider::Message::text_joined)
        .unwrap_or_default();
    first.starts_with("【摘要】") || last.starts_with(crate::words::STUCK_ASK)
}

/// How many tool results the conversation holds.
pub fn results_in(r: &Request) -> usize {
    r.messages
        .iter()
        .flat_map(|m| &m.content)
        .filter(|p| matches!(p, Part::ToolResult { .. }))
        .count()
}

/// All the text of the conversation.
pub fn all_text(r: &Request, role: Role) -> String {
    r.messages
        .iter()
        .filter(|m| m.role == role)
        .map(anybot_provider::Message::text_joined)
        .collect::<Vec<_>>()
        .join("\n")
}

impl Gateway for Scripted {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        self.seen.lock().unwrap().push(req.clone());
        let title = req.max_tokens.is_some() && !is_summary(&req) && !is_check(&req);
        let reply = if title {
            Reply::text("標題")
        } else {
            (self.rule)(&req)
        };
        let host = req.host;
        let log = self.host_log.clone();
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                tokio::time::sleep(reply.delay).await;
                if let Some(go) = reply.hold {
                    go.notified().await;
                }
                if let Some(link) = host {
                    for ask in reply.host {
                        let said = ask_host(&link, ask).await;
                        log.lock().unwrap().push(said);
                    }
                }
                for e in reply.events {
                    if tx.send(e).await.is_err() {
                        return;
                    }
                }
                if reply.hang {
                    tokio::time::sleep(Duration::from_secs(600)).await;
                }
            });
            Ok(rx)
        })
    }
}

/// A tool that counts how often it ran and answers by a rule on its arguments.
pub struct Probe {
    name: &'static str,
    category: Option<&'static str>,
    pub runs: Arc<AtomicUsize>,
    pub args_seen: Arc<Mutex<Vec<Value>>>,
    answer: Box<dyn Fn(&Value) -> ToolOutput + Send + Sync>,
    /// How long a run takes (stop cuts it short).
    pub takes: Duration,
    /// Set when a run was cut short by its future being dropped.
    pub dropped: Arc<std::sync::atomic::AtomicBool>,
    /// Its calls work one shared thing (the screen): one at a time.
    one: bool,
    /// What the tool declares its arguments are.
    schema: Value,
    /// What it does to the world (`Tool::kind`).
    kind: Option<&'static str>,
    /// A run starts only once this tool has been called (the test's gate instead of wall time).
    waits_for: Option<Arc<Probe>>,
}

impl Probe {
    /// A tool that answers at once with `answer`; the makers below change one thing of it.
    fn plain(
        name: &'static str,
        answer: impl Fn(&Value) -> ToolOutput + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            category: None,
            runs: Arc::default(),
            args_seen: Arc::default(),
            answer: Box::new(answer),
            takes: Duration::ZERO,
            dropped: Arc::default(),
            one: false,
            schema: json!({ "type": "object" }),
            kind: None,
            waits_for: None,
        }
    }

    pub fn new(
        name: &'static str,
        answer: impl Fn(&Value) -> ToolOutput + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self::plain(name, answer))
    }

    /// A tool that declares `schema` for its arguments and answers with `answer`.
    pub fn typed(
        name: &'static str,
        schema: Value,
        answer: impl Fn(&Value) -> ToolOutput + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            schema,
            ..Self::plain(name, answer)
        })
    }

    pub fn ok(name: &'static str) -> Arc<Self> {
        Self::new(name, |_| ToolOutput::ok("結果"))
    }

    /// A tool whose every result is new (numbered), so the loop counts each call as progress.
    pub fn counted(name: &'static str) -> Arc<Self> {
        let calls = std::sync::atomic::AtomicUsize::new(0);
        Self::new(name, move |_| {
            let k = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            ToolOutput::ok(format!("結果 {k}"))
        })
    }

    pub fn slow(name: &'static str, takes: Duration) -> Arc<Self> {
        Arc::new(Self {
            takes,
            ..Self::plain(name, |_| ToolOutput::ok("慢慢做完了"))
        })
    }

    pub fn in_category(name: &'static str, cat: &'static str) -> Arc<Self> {
        Arc::new(Self {
            category: Some(cat),
            ..Self::plain(name, |_| ToolOutput::ok("結果"))
        })
    }

    /// A tool whose runs end only after `other` has been called: no wall-clock race.
    pub fn after(name: &'static str, other: &Arc<Self>) -> Arc<Self> {
        Arc::new(Self {
            waits_for: Some(other.clone()),
            ..Self::plain(name, |_| ToolOutput::ok("慢慢做完了"))
        })
    }

    /// A slow tool whose calls run one at a time, like the screen's.
    pub fn one_at_a_time(name: &'static str, takes: Duration) -> Arc<Self> {
        let mut p = Self::slow(name, takes);
        if let Some(p) = Arc::get_mut(&mut p) {
            p.one = true;
        }
        p
    }

    /// Like `one_at_a_time`, but its runs begin only after `other` has been called: no wall-clock race.
    pub fn one_at_a_time_after(name: &'static str, other: &Arc<Self>) -> Arc<Self> {
        let mut p = Self::one_at_a_time(name, Duration::ZERO);
        if let Some(p) = Arc::get_mut(&mut p) {
            p.waits_for = Some(other.clone());
        }
        p
    }

    /// A slow tool that runs a command: its footprint is unknown, so it runs alone.
    pub fn running(name: &'static str, takes: Duration) -> Arc<Self> {
        let mut p = Self::slow(name, takes);
        if let Some(p) = Arc::get_mut(&mut p) {
            p.kind = Some("run");
        }
        p
    }

    pub fn count(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

struct DropFlag(Arc<std::sync::atomic::AtomicBool>, bool);

impl DropFlag {
    /// The run finished: dropping it now is not a cut.
    fn finish(&mut self) {
        self.1 = true;
    }
}

impl Drop for DropFlag {
    fn drop(&mut self) {
        if !self.1 {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}

impl Tool for Probe {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        "測試工具"
    }
    fn schema(&self) -> Value {
        self.schema.clone()
    }
    fn one_at_a_time(&self) -> bool {
        self.one
    }
    fn kind(&self) -> Option<&'static str> {
        self.kind
    }
    fn category(&self) -> Option<&str> {
        self.category
    }
    fn run(&self, args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        self.args_seen.lock().unwrap().push(args.clone());
        let out = (self.answer)(&args);
        // made before the future so that dropping it unpolled (a stop that
        // lands right after `tool.started`) also counts as cut short
        let mut guard = DropFlag(self.dropped.clone(), false);
        let takes = self.takes;
        let after = self.waits_for.clone();
        Box::pin(async move {
            if let Some(other) = after {
                for _ in 0..500 {
                    if other.count() > 0 {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
            tokio::time::sleep(takes).await;
            guard.finish();
            out
        })
    }
}

/// Put one question to the loop and say what it answered.
async fn ask_host(link: &anybot_provider::HostLink, ask: Ask) -> String {
    let question = |tool: &str, args: Value| anybot_provider::PermissionAsk {
        id: format!("q-{tool}-{args}"),
        title: args["title"]
            .as_str()
            .map_or_else(|| format!("title of {tool}"), str::to_owned),
        tool: tool.into(),
        args,
        own: false,
    };
    match ask {
        Ask::Tool(name, args) => match link.tool(name.into(), args).await {
            Some(r) => format!("tool:{}:{}", r.text, r.is_error),
            None => "tool:gone".into(),
        },
        Ask::Permission(tool, args) => {
            format!("permission:{}", link.permission(question(tool, args)).await)
        }
        Ask::Acted(tool) => format!("acted:{:?}", link.acted(question(tool, json!({}))).await),
        Ask::ActedOwn(tool) => {
            let mut q = question(tool, json!({ "path": "draft.md" }));
            q.own = true;
            format!("acted:{:?}", link.acted(q).await)
        }
        Ask::Settled(tool, args, ok) => settled(link, question(tool, args), ok, None).await,
        Ask::Edited(args, ok, e) => settled(link, question("edit_file", args), ok, Some(e)).await,
        Ask::Think(ms) => {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            "thought".into()
        }
    }
}

/// Ask whether it may act, and tell how it came out when it may.
async fn settled(
    link: &anybot_provider::HostLink,
    q: anybot_provider::PermissionAsk,
    ok: bool,
    edit: Option<anybot_provider::FileEdit>,
) -> String {
    let (id, allowed) = (q.id.clone(), link.permission(q).await);
    if allowed {
        link.settled(id, ok, edit).await;
    }
    format!("permission:{allowed}")
}
