//! Tests of the importer itself: a stop in the middle, a big folder.

use std::time::Instant;

use anybot_core::Lang;
use anybot_legacy::test_support::{Shape, write_old_folder};

use super::make::Job;
use super::{boot, source_of};
use crate::AppState;
use crate::test_support::{temp_db, vault_of};

fn rig(name: &str, shape: &Shape) -> (AppState, std::path::PathBuf) {
    let db = temp_db(name);
    let old = db.data_dir().join("old-folder");
    write_old_folder(&old, shape);
    (AppState::new(db.clone(), vault_of(&db)), old)
}

// FR-mig-5: an import cut off by a stop is taken back at the next start
#[tokio::test]
async fn a_cut_off_import_is_taken_back_at_start() {
    let (state, old) = rig("import-boot", &Shape::default());
    let data = state.imports().read(state.db(), &old).await.unwrap();
    let batch = state.db().import_start(&source_of(&old)).await.unwrap();
    let mut job = Job::new(&state, batch, &source_of(&old), Lang::ZhTw);
    job.all(&data).await.unwrap();
    assert_eq!(state.db().list_bots(false).await.unwrap().len(), 3);
    boot(&state).await;
    assert!(state.db().list_bots(false).await.unwrap().is_empty());
    assert_eq!(
        state.db().import_batch(batch).await.unwrap().unwrap().state,
        "failed"
    );
}

// NFR-mig-3: a folder with 10,000 messages imports within 30 seconds
#[tokio::test]
async fn ten_thousand_messages_import_in_time() {
    let (state, old) = rig(
        "import-big",
        &Shape {
            rounds: 5000,
            ..Shape::default()
        },
    );
    let started = Instant::now();
    let data = state.imports().read(state.db(), &old).await.unwrap();
    let batch = state.db().import_start(&source_of(&old)).await.unwrap();
    let mut job = Job::new(&state, batch, &source_of(&old), Lang::ZhTw);
    job.all(&data).await.unwrap();
    assert!(job.report.counts["messages"] >= 10_000);
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
// FR-mig-8: the report (counts, skipped, to do) is written as a file in either language
fn the_report_reads_in_both_languages() {
    let mut r = super::Report::default();
    r.add("bots", 2);
    r.keys_locked.push("xai".into());
    r.skills_pending.push((1, "notes".into()));
    let zh = r.markdown(Lang::ZhTw, "/old");
    assert!(zh.contains("xai") && zh.contains("notes") && zh.contains("/old"));
    let en = r.markdown(Lang::En, "/old");
    assert!(en.contains("Bots: 2"));
}

#[test]
// FR-mig-8: what still needs the person (refused skills and secrets, rules, ChatGPT) and what was left behind is in the report
fn the_report_lists_refusals_and_what_was_left() {
    let mut r = super::Report::default();
    r.skills_refused
        .push(("bad-skill".into(), "skill_too_big".into()));
    r.secrets_refused
        .push(("my card".into(), "secret_bad".into()));
    r.rules = 3;
    r.chatgpt = true;
    r.left.push(anybot_legacy::Skipped {
        name: "cache.db".into(),
        bytes: 9,
        why: "cache".into(),
    });
    for lang in [Lang::ZhTw, Lang::En] {
        let md = r.markdown(lang, "/old");
        for word in [
            "bad-skill",
            "skill_too_big",
            "my card",
            "secret_bad",
            "cache.db",
            "ChatGPT",
        ] {
            assert!(md.contains(word), "{lang:?} lacks {word}: {md}");
        }
    }
    let nothing = super::Report::default().markdown(Lang::En, "/old");
    assert!(!nothing.contains("ChatGPT"));
}

// wiki 22: a Bot that had skills ticked gets them ticked again once they are installed
#[tokio::test]
async fn an_old_bots_skill_selection_is_carried_over_by_name() {
    let (state, old) = rig("import-skill-ticks", &Shape::default());
    let data = state.imports().read(state.db(), &old).await.unwrap();
    let batch = state.db().import_start(&source_of(&old)).await.unwrap();
    let mut job = Job::new(&state, batch, &source_of(&old), Lang::ZhTw);
    job.all(&data).await.unwrap();
    let db = state.db();
    let bots = db.list_bots(false).await.unwrap();
    let master = bots.iter().find(|b| b.name == "Master").unwrap().id;
    let other = bots.iter().find(|b| b.name != "Master").unwrap().id;
    let ctx = |bot| anybot_store::ViewCtx {
        bot: Some(bot),
        device: None,
    };
    let (mode, _) = db
        .get_setting("bot.skills.mode", ctx(master))
        .await
        .unwrap();
    assert_eq!(mode, "selected");
    let (mode, _) = db.get_setting("bot.skills.mode", ctx(other)).await.unwrap();
    assert_eq!(mode, "all");

    let (id, _) = job
        .report
        .skills_pending
        .iter()
        .find(|(_, n)| n == "notes-helper")
        .unwrap();
    assert!(db.skill_ticks_of_bot(master).await.unwrap().is_empty());
    let installed = anybot_skills::pending::install(db, *id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        db.skill_ticks_of_bot(master).await.unwrap(),
        [installed.skill_id]
    );
    assert!(db.skill_ticks_of_bot(other).await.unwrap().is_empty());
}

/// Builds the data folder the performance numbers are measured on: imports the old folder
/// named in `target/perf-fixture/source.txt` into `target/perf-fixture/data` (a new folder).
/// Run by hand: `cargo test -p anybot-server --release perf_fixture_build -- --ignored`.
#[tokio::test]
#[ignore = "builds the measurement fixture from a real old folder; run by hand"]
async fn perf_fixture_build() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/perf-fixture");
    let source = std::fs::read_to_string(base.join("source.txt")).unwrap();
    let old = std::path::PathBuf::from(source.trim());
    let data_dir = base.join("data");
    assert!(!data_dir.exists(), "remove {data_dir:?} first");
    let db = anybot_store::Db::open(&data_dir).unwrap();
    let state = AppState::new(db.clone(), vault_of(&db));
    let data = state.imports().read(state.db(), &old).await.unwrap();
    let batch = state.db().import_start(&source_of(&old)).await.unwrap();
    let mut job = Job::new(&state, batch, &source_of(&old), Lang::ZhTw);
    job.all(&data).await.unwrap();
    println!("imported: {:?}", job.report.counts);
}
