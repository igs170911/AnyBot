//! Tests of the reader of the check before publishing.

use std::sync::{Arc, Mutex};

use anybot_tools::{BoxFuture, ModelAsk, PostCheck};

use super::{ENABLED, ModelPostCheck, RULES, verdict};

// FR-br-19
#[test]
fn the_first_line_decides() {
    assert_eq!(verdict("PASS"), Ok(None));
    assert_eq!(verdict("\n  pass, fine"), Ok(None));
    assert_eq!(
        verdict("FAIL: too rude\nmore"),
        Ok(Some("too rude".to_owned()))
    );
    assert!(matches!(verdict("FAIL"), Ok(Some(w)) if !w.is_empty()));
    assert!(verdict("maybe").is_err());
    assert!(verdict("  \n ").is_err());
}

struct Said(Mutex<Vec<(String, String)>>, Result<String, String>);

impl ModelAsk for Said {
    fn ask(&self, _bot: i64, system: &str, user: &str) -> BoxFuture<'_, Result<String, String>> {
        if let Ok(mut s) = self.0.lock() {
            s.push((system.to_owned(), user.to_owned()));
        }
        let r = self.1.clone();
        Box::pin(async move { r })
    }
}

async fn db(name: &str) -> anybot_store::Db {
    anybot_tools::test_support::setup(name, 0).await.db
}

async fn turn_on(db: &anybot_store::Db, bot: i64, rules: &str) {
    for (k, v) in [
        (ENABLED, serde_json::json!(true)),
        (RULES, serde_json::json!(rules)),
    ] {
        db.set_setting(k, anybot_store::Target::Bot(bot), v, "test")
            .await
            .expect("set");
    }
}

/// The call that is about to send, for `bot`.
fn ctx(db: &anybot_store::Db, bot: i64) -> anybot_tools::ToolContext {
    anybot_tools::ToolContext {
        db: db.clone(),
        bot_id: bot,
        thread_id: 1,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        stop: tokio::sync::watch::channel(false).1,
        permit: anybot_tools::Permit::unchecked(),
        sees: false,
        more: None,
    }
}

// FR-br-19
#[tokio::test]
async fn it_is_off_until_the_bot_turns_it_on_and_then_carries_the_rules() {
    let db = db("review-on").await;
    let bot = 1;
    let said = Arc::new(Said(Mutex::default(), Ok("FAIL: no names".into())));
    let check = ModelPostCheck::new(db.clone(), said.clone());
    assert_eq!(
        check.check(&ctx(&db, bot), "hello").await,
        Ok(None),
        "off by default"
    );
    assert!(
        said.0.lock().expect("lock").is_empty(),
        "no model call while off"
    );
    turn_on(&db, bot, "No real names").await;
    assert_eq!(
        check.check(&ctx(&db, bot), "hello Bob").await,
        Ok(Some("no names".to_owned()))
    );
    let seen = said.0.lock().expect("lock");
    assert!(seen[0].1.contains("No real names") && seen[0].1.contains("hello Bob"));
}

// FR-br-19
#[tokio::test]
async fn a_model_that_cannot_answer_is_an_error_not_a_pass() {
    let db = db("review-err").await;
    turn_on(&db, 1, "").await;
    let said = Arc::new(Said(Mutex::default(), Err("no model".into())));
    let check = ModelPostCheck::new(db.clone(), said);
    assert_eq!(
        check.check(&ctx(&db, 1), "hi").await,
        Err("no model".to_owned())
    );
}
