//! The skills the old-data import of an earlier version left waiting.

use crate::pack::Incoming;
use crate::pending::{install, stage};

// a skill the old-data import left waiting is still ticked for the Bots it came with
#[tokio::test]
async fn an_imported_waiting_skill_is_ticked_for_its_bots_on_install() {
    let db = anybot_tools::test_support::temp_db("pending-imported");
    let bot = db
        .create_bot(anybot_store::NewBot {
            name: "甲".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("甲"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    let md = "---\nname: a\ndescription: about a\n---\none";
    let files = vec![Incoming::new("SKILL.md", md)];
    let id = stage(&db, "import", "", None, files).await.unwrap();
    db.pending_add_bots(id, vec![bot.id]).await.unwrap();
    let done = install(&db, id).await.unwrap().unwrap();
    assert_eq!(
        db.skill_ticks_of_bot(bot.id).await.unwrap(),
        vec![done.skill_id]
    );
}
