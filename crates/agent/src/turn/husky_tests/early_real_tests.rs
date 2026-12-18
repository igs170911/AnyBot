//! How much sooner the first step of a batch is done when it is done while the call is still being written (M6-操作打磨.5b6).
//!
//! The same task each time (a batch of five actions on the fake screen), once as it is now and once with the pieces of
//! the arguments left out of what the loop gets (what the loop did before: the call is done when it is complete). The
//! numbers are printed: they are for the notes of the ticket, there is nothing to pass.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anybot_provider::husky::Husky;
use anybot_provider::{DoneReason, Event, ProviderError, Request};
use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::test_support::{AcceptAll, AllowAll};
use anybot_tools::{PermitCheck, Toolbox};
use tokio::sync::mpsc;

use super::Real;
use crate::test_support::wait_for;
use crate::{Gateway, SendMode};

const TASK: &str = "Call the computer tool exactly once: action batch, with these five steps in this order: \
click the button named 1, click the button named +, click the button named 2, click the button named =, \
then type 9 into the field named Display. Name each element with the name field (never an id), and do not take \
a screenshot first. When it is done, answer with the word done.";

/// When things happened, from the moment the person's message was sent.
#[derive(Default)]
struct Marks {
    sent: Option<Instant>,
    first_piece: Option<Instant>,
    call_end: Option<Instant>,
}

/// Passes the events of `inner` on, noting when the call's pieces and the complete call came; `keep_pieces: false` leaves
/// the pieces out.
struct Timed {
    inner: Arc<dyn Gateway>,
    marks: Arc<Mutex<Marks>>,
    keep_pieces: bool,
}

impl Gateway for Timed {
    fn chat(
        &self,
        provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        let titles = req.max_tokens.is_some();
        let (marks, keep) = (self.marks.clone(), self.keep_pieces);
        let started = self.inner.chat(provider_id, req);
        Box::pin(async move {
            let mut rx = started.await?;
            if titles {
                return Ok(rx);
            }
            let (tx, out) = mpsc::channel(16);
            tokio::spawn(async move {
                while let Some(ev) = rx.recv().await {
                    {
                        let now = Instant::now();
                        let mut m = marks.lock().unwrap();
                        match &ev {
                            Event::ToolArgsDelta { .. } => {
                                m.first_piece.get_or_insert(now);
                            }
                            Event::ToolCall { .. } => {
                                m.call_end.get_or_insert(now);
                            }
                            _ => {}
                        }
                    }
                    if !keep && matches!(ev, Event::ToolArgsDelta { .. }) {
                        continue;
                    }
                    if tx.send(ev).await.is_err() {
                        return;
                    }
                }
            });
            Ok(out)
        })
    }
}

/// A model that writes the call letter by letter, like a service that streams the arguments (simulated).
struct Typing {
    text: String,
    piece: usize,
    gap: Duration,
}

impl Gateway for Typing {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        let answers = req.max_tokens.is_some()
            || req.messages.iter().any(|m| {
                m.content
                    .iter()
                    .any(|p| matches!(p, anybot_provider::Part::ToolResult { .. }))
            });
        let (text, piece, gap) = (self.text.clone(), self.piece, self.gap);
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                if answers {
                    let _ = tx
                        .send(Event::TextDelta {
                            text: "done".into(),
                        })
                        .await;
                    let done = Event::Done {
                        reason: DoneReason::Stop,
                    };
                    let _ = tx.send(done).await;
                    return;
                }
                let chars: Vec<char> = text.chars().collect();
                for part in chars.chunks(piece) {
                    tokio::time::sleep(gap).await;
                    let delta = part.iter().collect();
                    let ev = Event::ToolArgsDelta {
                        id: "c1".into(),
                        name: "computer".into(),
                        delta,
                    };
                    if tx.send(ev).await.is_err() {
                        return;
                    }
                }
                let ev = Event::ToolCall {
                    id: "c1".into(),
                    name: "computer".into(),
                    args_json: text,
                };
                let _ = tx.send(ev).await;
                let _ = tx
                    .send(Event::Done {
                        reason: DoneReason::ToolCalls,
                    })
                    .await;
            });
            Ok(rx)
        })
    }
}

/// What one run measured, in milliseconds from the message sent.
struct Run {
    first_step: Option<u128>,
    first_piece: Option<u128>,
    call_end: Option<u128>,
    total: u128,
    acts: usize,
}

async fn run_once(name: &str, gateway: Arc<dyn Gateway>, marks: Arc<Mutex<Marks>>) -> Run {
    let fake = FakeScreen::demo();
    let screen =
        Screen::new(Arc::new(fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let mut tb = Toolbox::empty().with_gate(Arc::new(AllowAll));
    for t in screen.tools(&check) {
        tb.register(t);
    }
    let (db, agent, bot, thread) = crate::test_support::build(name, 1, gateway, tb).await;
    let models = vec![anybot_store::BotModel {
        rank: 0,
        provider_id: 1,
        model: Husky::MODEL.into(),
        thinking: "auto".into(),
    }];
    db.set_bot_models(bot, models).await.unwrap();
    let began = Instant::now();
    marks.lock().unwrap().sent = Some(began);
    let watch = fake.clone();
    let first: Arc<Mutex<Option<Instant>>> = Arc::default();
    let seen = first.clone();
    let poll = tokio::spawn(async move {
        loop {
            if !watch.acts().is_empty() {
                *seen.lock().unwrap() = Some(Instant::now());
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    });
    agent
        .send(thread, "c1".into(), TASK.into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    let total = began.elapsed().as_millis();
    poll.abort();
    let m = marks.lock().unwrap();
    let ms = |t: Option<Instant>| t.map(|t| t.duration_since(began).as_millis());
    Run {
        first_step: ms(*first.lock().unwrap()),
        first_piece: ms(m.first_piece),
        call_end: ms(m.call_end),
        total,
        acts: fake.acts().len(),
    }
}

fn show(label: &str, runs: &[Run]) {
    for (i, r) in runs.iter().enumerate() {
        eprintln!(
            "early-measure {label} #{i}: first_piece={:?} call_end={:?} first_step={:?} total={} acts={}",
            r.first_piece, r.call_end, r.first_step, r.total, r.acts
        );
    }
}

// M6-操作打磨.5b6: measured by hand, nothing to pass but that the task was done
#[tokio::test]
#[ignore = "real husky, measures by hand: cargo test -p anybot-agent real_husky_batch_timing -- --ignored --nocapture"]
async fn real_husky_batch_timing() {
    for (label, keep) in [("before(no pieces)", false), ("after(early)", true)] {
        let mut runs = Vec::new();
        for i in 0..3 {
            let marks = Arc::new(Mutex::new(Marks::default()));
            let gw = Arc::new(Timed {
                inner: Real::husky(),
                marks: marks.clone(),
                keep_pieces: keep,
            });
            runs.push(run_once(&format!("early-real-{keep}-{i}"), gw, marks).await);
        }
        show(label, &runs);
        assert!(runs.iter().all(|r| r.acts >= 4), "the task was not done");
    }
}

// M6-操作打磨.5b6: a simulated service that streams the arguments letter by letter (nothing real is called)
#[tokio::test]
#[ignore = "simulated streaming, measures by hand: cargo test -p anybot-agent simulated_batch_timing -- --ignored --nocapture"]
async fn simulated_batch_timing() {
    let steps = [
        r#"{"action":"click","name":"1"}"#,
        r#"{"action":"click","name":"+"}"#,
        r#"{"action":"click","name":"2"}"#,
        r#"{"action":"click","name":"="}"#,
        r#"{"action":"type","name":"Display","text":"9"}"#,
    ];
    let text = format!(r#"{{"action":"batch","steps":[{}]}}"#, steps.join(","));
    for (label, keep) in [("before(no pieces)", false), ("after(early)", true)] {
        let mut runs = Vec::new();
        for i in 0..3 {
            let marks = Arc::new(Mutex::new(Marks::default()));
            let typing = Arc::new(Typing {
                text: text.clone(),
                piece: 8,
                gap: Duration::from_millis(30),
            });
            let gw = Arc::new(Timed {
                inner: typing,
                marks: marks.clone(),
                keep_pieces: keep,
            });
            runs.push(run_once(&format!("early-sim-{keep}-{i}"), gw, marks).await);
        }
        show(label, &runs);
    }
}
