//! The hourly cleanup is really started with the server and does every part
//! of its work: each part is tested where it lives, and one of them was once
//! never called (FR-skill-22).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use anybot_store::{Attachment, NewBot, NewFile, NewSkill, SkillFile};

use crate::AppState;
use crate::test_support::{temp_db, vault_of};

const DAY_MS: i64 = 24 * 3600 * 1000;

/// One of everything the cleanup removes once it is old.
struct Things {
    attachment: String,
    shot: String,
    skill: i64,
    skill_cache: PathBuf,
    bot: i64,
    blob: PathBuf,
    output: PathBuf,
}

async fn make(state: &AppState, tag: &str) -> Things {
    let db = state.db();
    let data = anybot_tools::paths::data_dir(db);
    let attachment = Attachment {
        id: tag.bytes().map(|b| format!("{b:02x}")).collect(),
        name: "沒送出.txt".into(),
        bytes: 2,
        mime: "text/plain".into(),
        image: false,
    };
    db.add_attachment(attachment.clone(), tag.as_bytes().to_vec())
        .await
        .unwrap();
    let src = data.join(format!("{tag}.png"));
    std::fs::write(&src, tag).unwrap();
    let shot = NewFile {
        name: "截圖.png".into(),
        bot_id: 1,
        thread_id: None,
        machine: "host".into(),
    };
    let shot = db.import_temp_file(src, shot, true).await.unwrap();
    let new = NewSkill {
        id: None,
        name: format!("skill-{tag}"),
        description: "d".into(),
        source: "manual".into(),
        builtin_key: None,
        note: String::new(),
        files: vec![SkillFile::new("SKILL.md", b"x".to_vec())],
    };
    let (skill, _) = db.skill_save(new).await.unwrap();
    let (skill_cache, _) = anybot_skills::cache::ensure(db, &data, skill)
        .await
        .unwrap();
    db.skill_delete(skill).await.unwrap();
    let bot = NewBot {
        name: format!("刪掉的{tag}"),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(tag),
        pinned: false,
        sort: None,
        group_id: None,
    };
    let bot = db.create_bot(bot).await.unwrap().id;
    db.delete_bot(bot).await.unwrap();
    let hash = db.put_blob(tag.repeat(50).into_bytes()).await.unwrap();
    let blob = db.blobs_folder().join(&hash[..2]).join(&hash);
    let output = data.join("tool-output").join(format!("{tag}.txt"));
    std::fs::create_dir_all(output.parent().unwrap()).unwrap();
    std::fs::write(&output, tag).unwrap();
    Things {
        attachment: attachment.id,
        shot: shot.id,
        skill,
        skill_cache,
        bot,
        blob,
        output,
    }
}

/// What of `t` is still there.
async fn left(state: &AppState, t: &Things) -> Vec<&'static str> {
    let db = state.db();
    let there = [
        (
            "attachment",
            db.get_attachment(&t.attachment).await.unwrap().is_some(),
        ),
        ("screenshot", db.get_file(&t.shot).await.unwrap().is_some()),
        ("skill", db.skill_get(t.skill).await.unwrap().is_some()),
        ("skill cache", t.skill_cache.exists()),
        ("bot", db.get_bot(t.bot).await.unwrap().is_some()),
        ("blob", t.blob.exists()),
        ("old tool output", t.output.exists()),
    ];
    there.iter().filter(|(_, y)| *y).map(|(n, _)| *n).collect()
}

// FR-out-13, FR-act-6, FR-skill-22
#[tokio::test]
async fn a_started_server_removes_every_kind_of_leftover_once_it_is_old() {
    let db = temp_db("upkeep-hourly");
    let state = AppState::new(db.clone(), vault_of(&db));
    let old = make(&state, "old").await;
    let long_ago = SystemTime::now() - Duration::from_secs(40 * 24 * 3600);
    for f in [&old.blob, &old.output] {
        let f = std::fs::File::options().write(true).open(f).unwrap();
        f.set_modified(long_ago).unwrap();
    }
    anybot_store::scratch::older(&db, 40 * DAY_MS)
        .await
        .unwrap();
    let new = make(&state, "new").await;
    let everything = left(&state, &new).await;
    assert_eq!(everything.len(), 7);
    assert_eq!(left(&state, &old).await, everything);

    let (listener, _) = crate::bind("127.0.0.1", 0).await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::serve(listener, state.clone(), async {
        let _ = stopped.await;
    }));
    let mut rest = everything.clone();
    for _ in 0..500 {
        rest = left(&state, &old).await;
        if rest.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(rest.is_empty(), "never removed: {rest:?}");
    let _ = stop.send(());
    let _ = server.await;
    assert_eq!(left(&state, &new).await, everything, "what is new stays");
}
