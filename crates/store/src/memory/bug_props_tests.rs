//! Property tests for the fixed memory bugs (#689).

use super::{ChunkIn, MemSave, Origin};
use crate::Db;
use crate::test_support::temp_dir;
use proptest::prelude::*;

fn save(note: Option<i64>, title: &str, body: &str) -> MemSave {
    MemSave {
        note_id: note,
        title: Some(title.into()),
        kind: None,
        scope: None,
        owner_bot: Some(1),
        pinned: None,
        body: body.into(),
        made_by: "bot".into(),
        author: "bot:1".into(),
        from: Some(Origin {
            seq: 7,
            thread_id: Some(2),
            bot_id: Some(1),
        }),
        new_version: true,
        chunks: vec![ChunkIn {
            heading: "h".into(),
            body: body.into(),
            stale: false,
            index: body.to_lowercase(),
        }],
        links: Vec::new(),
    }
}

#[derive(Debug, Clone)]
enum Op {
    Save(Option<usize>, String),
    Delete(usize),
    Restore(usize),
    Purge,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (proptest::option::of(0usize..6), "[a-z]{1,6}").prop_map(|(n, b)| Op::Save(n, b)),
        (0usize..6).prop_map(Op::Delete),
        (0usize..6).prop_map(Op::Restore),
        Just(Op::Purge),
    ]
}

// bug: bb0a837f
#[test]
fn every_change_to_the_notes_raises_the_memory_generation() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let db = Db::open(&temp_dir("mem-gen-prop")).unwrap();
    let seen = std::cell::Cell::new(0u32);
    proptest!(ProptestConfig::with_cases(48), |(ops in proptest::collection::vec(op(), 1..8))| {
        rt.block_on(async {
            let mut ids: Vec<i64> = Vec::new();
            for o in &ops {
                let before = db.memory_generation();
                match o {
                    Op::Save(n, body) => {
                        seen.set(seen.get() + 1);
                        let note = n.and_then(|i| ids.get(i).copied());
                        let title = format!("note {}", seen.get());
                        if let Ok(saved) = db.memory_save(save(note, &title, body)).await {
                            ids.push(saved.id);
                        }
                    }
                    Op::Delete(i) => {
                        if let Some(id) = ids.get(*i) {
                            let _ = db.memory_delete(*id).await;
                        }
                    }
                    Op::Restore(i) => {
                        if let Some(id) = ids.get(*i) {
                            let _ = db.memory_restore(*id).await;
                        }
                    }
                    Op::Purge => {
                        let _ = db.memory_purge(i64::MAX).await;
                    }
                }
                let after = db.memory_generation();
                let is_noop = matches!(o, Op::Delete(i) | Op::Restore(i) if ids.get(*i).is_none());
                if !is_noop {
                    prop_assert!(after > before, "{o:?} did not raise the generation");
                }
            }
            Ok(())
        })?;
    });
}
