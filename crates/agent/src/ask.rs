//! One question to a Bot's own model, for the work memory does in the background.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_provider::{ErrorKind, Message, ProviderError, Request, Role, Thinking, Usage};
use anybot_store::{Db, NewEvent};
use anybot_tools::{BoxFuture, ModelAsk};
use serde_json::{Value, json};

use crate::Gateway;
use crate::looping::ask_text_with_usage;

/// Answer length allowed for background asks (curate, learn, workflow model
/// cards). 8,192 gives structured JSON outputs and rich markdown cards enough
/// room without getting truncated mid-object.
const MAX_TOKENS: u32 = 8192;
/// How long the model gets to answer.
const WAIT: Duration = Duration::from_secs(120);

/// Asks a Bot's models in order (main, then fallbacks) through the gateway.
#[derive(Clone)]
pub struct GatewayAsk {
    db: Db,
    gateway: Arc<dyn Gateway>,
}

impl std::fmt::Debug for GatewayAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GatewayAsk")
    }
}

impl GatewayAsk {
    /// Questions for the Bots of `db`, sent through `gateway`.
    pub fn new(db: Db, gateway: Arc<dyn Gateway>) -> Self {
        Self { db, gateway }
    }
}

/// The body of a `model.call` made outside a turn: what it used, and why it failed.
pub(crate) fn call_body(
    provider_id: i64,
    model: &str,
    began: Instant,
    used: Usage,
    error: Option<&ProviderError>,
) -> Value {
    json!({
        "provider_id": provider_id,
        "model": model,
        "input": used.input,
        "output": used.output,
        "cache_read": used.cache_read,
        "cache_write": used.cache_write,
        "duration_ms": u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        "error_kind": error.map(|e| e.kind.name()),
        "error_message": error.map(|e| anybot_provider::scrub(&e.message)),
    })
}

impl GatewayAsk {
    /// One question to one model of one service, no tools (a workflow's
    /// model card, FR-wf-6).
    pub async fn ask_model(
        &self,
        provider_id: i64,
        model: &str,
        system: &str,
        user: &str,
    ) -> Result<String, String> {
        self.asked(None, provider_id, model, system, user).await
    }

    /// Ask, and count the call for the service and for `bot` (a workflow's card has none).
    async fn asked(
        &self,
        bot: Option<i64>,
        provider_id: i64,
        model: &str,
        system: &str,
        user: &str,
    ) -> Result<String, String> {
        let mut messages = Vec::new();
        if !system.trim().is_empty() {
            messages.push(Message::text(Role::System, system.to_owned()));
        }
        messages.push(Message::text(Role::User, user.to_owned()));
        let req = Request {
            model: model.to_owned(),
            messages,
            tools: Vec::new(),
            thinking: Thinking::Fast,
            max_tokens: Some(MAX_TOKENS),
            session: None,
            host: None,
            cwd: None,
        };
        let began = Instant::now();
        let got = ask_text_with_usage(&self.gateway, provider_id, req);
        let (got, used) = match tokio::time::timeout(WAIT, got).await {
            Ok(Ok((text, used))) => (Ok(text), used.unwrap_or_default()),
            Ok(Err(e)) => (Err(e), Usage::default()),
            Err(_) => {
                let mut e = ProviderError::new(ErrorKind::Temporary);
                e.message = "timed out".to_owned();
                (Err(e), Usage::default())
            }
        };
        let body = call_body(provider_id, model, began, used, got.as_ref().err());
        self.count(bot, body).await;
        match got {
            Ok(t) if !t.trim().is_empty() => Ok(t),
            Ok(_) => Err("empty answer".to_owned()),
            Err(e) => Err(e.message),
        }
    }

    /// Put the call among the events: it is no part of any conversation.
    async fn count(&self, bot: Option<i64>, mut body: Value) {
        body["purpose"] = json!("background");
        let mut e = NewEvent::new("model.call", "bot", body.to_string());
        e.bot_id = bot;
        if let Err(e) = self.db.append(e).await {
            eprintln!("database error: {e}");
        }
    }
}

impl ModelAsk for GatewayAsk {
    fn ask(&self, bot: i64, system: &str, user: &str) -> BoxFuture<'_, Result<String, String>> {
        let (system, user) = (system.to_owned(), user.to_owned());
        Box::pin(async move {
            let models = self
                .db
                .get_bot_models(bot)
                .await
                .map_err(|e| e.to_string())?;
            let mut last = "no model".to_owned();
            for m in models {
                match self
                    .asked(Some(bot), m.provider_id, &m.model, &system, &user)
                    .await
                {
                    Ok(t) => return Ok(t),
                    Err(e) => last = e,
                }
            }
            Err(last)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Setup, Step, setup};

    async fn ask(s: &Setup, bot: i64) -> Option<String> {
        let a = GatewayAsk::new(s.db.clone(), s.fake.clone());
        a.ask(bot, "整理", "對話").await.ok()
    }

    #[tokio::test]
    async fn the_first_model_of_the_bot_answers() {
        let s = setup("ask-first", 2).await;
        s.fake.title_script(vec![Step::Text("[]"), Step::Done]);
        assert_eq!(ask(&s, s.bot).await.as_deref(), Some("[]"));
        let calls = s.fake.title_calls();
        let own = s.db.get_bot_models(s.bot).await.unwrap();
        assert_eq!(calls[0].0, own[0].provider_id);
        assert_eq!(calls[0].1.model, own[0].model);
    }

    // INV-usage-3
    #[tokio::test]
    async fn what_the_background_uses_is_on_the_usage_page() {
        let s = setup("ask-usage", 1).await;
        s.fake
            .title_script(vec![Step::Text("[]"), Step::Usage(700, 30), Step::Done]);
        assert!(ask(&s, s.bot).await.is_some());
        let a = GatewayAsk::new(s.db.clone(), s.fake.clone());
        let m = s.db.get_bot_models(s.bot).await.unwrap().remove(0);
        s.fake
            .title_script(vec![Step::Text("好"), Step::Usage(50, 5), Step::Done]);
        a.ask_model(m.provider_id, &m.model, "", "卡片")
            .await
            .unwrap();
        s.fake
            .title_script(vec![Step::Fail(anybot_provider::ErrorKind::Temporary)]);
        assert!(ask(&s, s.bot).await.is_none());
        let seen = async || {
            let r = s.db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
            r.days
                .iter()
                .map(|d| (d.bot_id, d.calls, d.input, d.output))
                .collect::<Vec<_>>()
        };
        let want = vec![(0, 1, 50, 5), (s.bot, 2, 700, 30)];
        assert_eq!(seen().await, want);
        s.db.rebuild_derived().await.unwrap();
        assert_eq!(seen().await, want, "worked out again from the events");
    }

    async fn two_models(name: &str) -> (Setup, Vec<anybot_store::BotModel>) {
        let s = setup(name, 2).await;
        let mut models = s.db.get_bot_models(s.bot).await.unwrap();
        models.sort_by_key(|m| m.provider_id);
        for (i, m) in models.iter_mut().enumerate() {
            m.rank = i64::try_from(i).unwrap();
        }
        s.db.set_bot_models(s.bot, models.clone()).await.unwrap();
        (s, models)
    }

    // FR-mem-26
    #[tokio::test]
    async fn a_failing_main_model_falls_back_to_the_next() {
        let (s, m) = two_models("ask-fallback").await;
        s.fake.title_script_for(
            m[0].provider_id,
            vec![Step::Fail(anybot_provider::ErrorKind::Temporary)],
        );
        s.fake
            .title_script_for(m[1].provider_id, vec![Step::Text("備援答"), Step::Done]);
        assert_eq!(ask(&s, s.bot).await.as_deref(), Some("備援答"));
        let used: Vec<i64> = s.fake.title_calls().iter().map(|c| c.0).collect();
        assert_eq!(used, vec![m[0].provider_id, m[1].provider_id]);
    }

    #[tokio::test]
    async fn a_working_main_model_never_calls_the_fallback() {
        let (s, m) = two_models("ask-main-only").await;
        s.fake
            .title_script_for(m[0].provider_id, vec![Step::Text("主答"), Step::Done]);
        s.fake
            .title_script_for(m[1].provider_id, vec![Step::Text("備援答"), Step::Done]);
        assert_eq!(ask(&s, s.bot).await.as_deref(), Some("主答"));
        assert_eq!(s.fake.title_calls().len(), 1);
    }

    #[tokio::test]
    async fn a_bot_without_a_model_or_a_failing_model_gives_none() {
        let s = setup("ask-none", 1).await;
        s.db.set_bot_models(s.bot, Vec::new()).await.unwrap();
        assert!(ask(&s, s.bot).await.is_none());
        let t = setup("ask-fail", 1).await;
        t.fake
            .title_script(vec![Step::Fail(anybot_provider::ErrorKind::Temporary)]);
        assert!(ask(&t, t.bot).await.is_none());
    }

    #[derive(Default)]
    struct Spy {
        ended: std::sync::Mutex<Vec<(i64, i64)>>,
    }

    impl anybot_tools::Curator for Spy {
        fn turn_ended(&self, bot: i64, thread: i64) {
            self.ended.lock().unwrap().push((bot, thread));
        }
        fn before_summary(&self, thread: i64) -> BoxFuture<'_, ()> {
            let _ = thread;
            Box::pin(async {})
        }
    }

    // FR-mem-26
    #[tokio::test]
    async fn the_curator_is_told_when_a_turn_ends() {
        let s = setup("ask-curator", 1).await;
        let spy = Arc::new(Spy::default());
        let agent = crate::Agent::with_toolbox(
            s.db.clone(),
            s.fake.clone(),
            crate::test_support::open_toolbox(),
        )
        .with_curator(spy.clone());
        agent
            .send(s.thread, "a".into(), "你好".into(), crate::SendMode::Queue)
            .await
            .unwrap();
        crate::test_support::wait_for(&s.db, s.thread, "turn.ended", 1).await;
        for _ in 0..200 {
            if !spy.ended.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(*spy.ended.lock().unwrap(), vec![(s.bot, s.thread)]);
    }
}
