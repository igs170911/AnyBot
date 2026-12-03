//! One question to a Bot's own model, for the work memory does in the background.

use std::sync::Arc;
use std::time::Duration;

use anybot_provider::{Message, Request, Role, Thinking};
use anybot_store::Db;
use anybot_tools::{BoxFuture, ModelAsk};

use crate::Gateway;
use crate::looping::ask_text;

/// Answer length allowed.
const MAX_TOKENS: u32 = 3000;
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
                let req = Request {
                    model: m.model,
                    messages: vec![
                        Message::text(Role::System, system.clone()),
                        Message::text(Role::User, user.clone()),
                    ],
                    tools: Vec::new(),
                    thinking: Thinking::Fast,
                    max_tokens: Some(MAX_TOKENS),
                    session: None,
                    host: None,
                };
                match tokio::time::timeout(WAIT, ask_text(&self.gateway, m.provider_id, req)).await
                {
                    Ok(Ok(t)) if !t.trim().is_empty() => return Ok(t),
                    Ok(Ok(_)) => last = "empty answer".to_owned(),
                    Ok(Err(e)) => last = e.message,
                    Err(_) => last = "timed out".to_owned(),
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
