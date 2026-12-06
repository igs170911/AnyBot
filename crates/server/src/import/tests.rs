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
