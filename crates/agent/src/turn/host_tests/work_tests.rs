//! An external agent is asked to work in the Bot's work folder (INV-acp-2).

use std::sync::{Arc, Mutex};

use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;

// INV-acp-2
#[tokio::test]
async fn the_request_to_an_external_agent_names_the_bots_work_folder() {
    let seen = Arc::new(Mutex::new(None));
    let keep = seen.clone();
    let l = lp("host-work", vec![], None, move |req| {
        *keep.lock().unwrap() = req.cwd.clone();
        Reply::text("agent done")
    })
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    let home = std::env::home_dir().unwrap();
    let work = anybot_tools::paths::work_dir(&l.db, l.bot, None, &home).await;
    assert_eq!(seen.lock().unwrap().clone(), Some(work));
}
