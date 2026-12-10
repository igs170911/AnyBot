//! State-machine tests of the store invariants about notes and deleted Bots (docs/INVARIANTS.md).

use std::collections::{BTreeMap, HashSet};

use proptest::prelude::*;

use crate::invariants_tests::{failed, run};
use crate::memory::{MemFilter, MemSave};
use crate::test_support::temp_dir;
use crate::{Db, NewBot};

// ---------------------------------------------------------------- notes (memory)

#[derive(Debug, Clone)]
enum NoteOp {
    Save { slot: usize, body: String },
    Delete(usize),
    Restore(usize),
    Purge(bool),
}

fn note_op() -> impl Strategy<Value = NoteOp> {
    prop_oneof![
        4 => (0usize..4, "[a-c]{0,3}").prop_map(|(slot, body)| NoteOp::Save { slot, body }),
        2 => (0usize..4).prop_map(NoteOp::Delete),
        2 => (0usize..4).prop_map(NoteOp::Restore),
        1 => any::<bool>().prop_map(NoteOp::Purge),
    ]
}

#[derive(Debug, Default, Clone)]
struct NoteModel {
    id: Option<i64>,
    versions: Vec<String>,
    deleted: bool,
}

/// Slots 0 and 1 are for Bot 1 alone, slot 2 for Bot 2 alone, slot 3 for every Bot.
fn scope_of(slot: usize) -> (&'static str, i64) {
    match slot {
        0 | 1 => ("bot", 1),
        2 => ("bot", 2),
        _ => ("all", 1),
    }
}

fn save(slot: usize, id: Option<i64>, body: &str) -> MemSave {
    let (scope, owner) = scope_of(slot);
    MemSave {
        note_id: id,
        title: Some(format!("note-{slot}")),
        kind: None,
        scope: Some(scope.into()),
        owner_bot: Some(owner),
        pinned: None,
        body: body.into(),
        made_by: "bot".into(),
        author: "bot:1".into(),
        from: None,
        new_version: true,
        chunks: vec![],
        links: vec![],
    }
}

async fn note_step(db: &Db, m: &mut [NoteModel], op: &NoteOp) -> Result<(), TestCaseError> {
    match op {
        NoteOp::Save { slot, body } => {
            let n = &mut m[*slot];
            if n.deleted {
                return Ok(());
            }
            let note = db
                .memory_save(save(*slot, n.id, body))
                .await
                .map_err(failed)?;
            n.id = Some(note.id);
            if n.versions.last() != Some(body) {
                n.versions.push(body.clone());
            }
        }
        NoteOp::Delete(slot) => {
            if let Some(id) = m[*slot].id {
                let done = db.memory_delete(id).await.map_err(failed)?;
                prop_assert_eq!(done, !m[*slot].deleted);
                m[*slot].deleted = true;
            }
        }
        NoteOp::Restore(slot) => {
            if let Some(id) = m[*slot].id {
                let done = db.memory_restore(id).await.map_err(failed)?;
                prop_assert_eq!(done, m[*slot].deleted);
                m[*slot].deleted = false;
            }
        }
        NoteOp::Purge(all) => {
            let gone = db
                .memory_purge(if *all { i64::MAX } else { 0 })
                .await
                .map_err(failed)?;
            let n_deleted = m.iter().filter(|n| n.deleted).count();
            prop_assert_eq!(gone, if *all { n_deleted } else { 0 });
            if *all {
                m.iter_mut()
                    .filter(|n| n.deleted)
                    .for_each(|n| *n = NoteModel::default());
            }
        }
    }
    Ok(())
}

async fn check_notes(db: &Db, m: &[NoteModel]) -> Result<(), TestCaseError> {
    for n in m {
        let Some(id) = n.id else { continue };
        let note = db.memory_note(id).await.map_err(failed)?;
        let note = note.ok_or_else(|| failed("note vanished"))?;
        // INV-mem-1: every version is kept, newest first, and the note is the newest
        let versions = db.memory_versions(id).await.map_err(failed)?;
        let got: Vec<&str> = versions.iter().map(|v| v.body.as_str()).collect();
        let want: Vec<&str> = n.versions.iter().rev().map(String::as_str).collect();
        prop_assert_eq!(got, want);
        prop_assert_eq!(&note.body, n.versions.last().map_or("", String::as_str));
        prop_assert_eq!(note.deleted_ms.is_some(), n.deleted);
    }
    // INV-mem-2: a deleted note is only in the deleted list, a live one only in the live list
    let live: Vec<i64> = db
        .memory_list(MemFilter::default())
        .await
        .map_err(failed)?
        .iter()
        .map(|x| x.id)
        .collect();
    let dead: Vec<i64> = db
        .memory_list(MemFilter {
            deleted: true,
            ..MemFilter::default()
        })
        .await
        .map_err(failed)?
        .iter()
        .map(|x| x.id)
        .collect();
    for n in m {
        if let Some(id) = n.id {
            prop_assert_eq!(
                (live.contains(&id), dead.contains(&id)),
                (!n.deleted, n.deleted)
            );
        }
    }
    // INV-mem-3: a Bot sees its own notes and the ones for all Bots, never another Bot's
    for bot in [1, 2, 3] {
        let f = MemFilter {
            bot: Some(bot),
            ..MemFilter::default()
        };
        let seen: HashSet<i64> = db
            .memory_list(f)
            .await
            .map_err(failed)?
            .iter()
            .map(|x| x.id)
            .collect();
        let always: HashSet<i64> = db
            .memory_always(bot)
            .await
            .map_err(failed)?
            .iter()
            .map(|x| x.id)
            .collect();
        for (slot, n) in m.iter().enumerate() {
            let Some(id) = n.id else { continue };
            let (scope, owner) = scope_of(slot);
            let visible = !n.deleted && (scope == "all" || owner == bot);
            prop_assert_eq!(seen.contains(&id), visible, "slot {} bot {}", slot, bot);
            prop_assert!(!always.contains(&id) || visible);
        }
    }
    Ok(())
}

proptest! {
    // INV-mem-1, INV-mem-2, INV-mem-3, INV-mem-4
    #[test]
    fn notes_keep_their_versions_through_delete_restore_and_purge(ops in prop::collection::vec(note_op(), 1..30)) {
        run(async {
            let db = Db::open(&temp_dir("inv-notes")).map_err(failed)?;
            let mut model = vec![NoteModel::default(); 4];
            for op in &ops {
                note_step(&db, &mut model, op).await?;
                // INV-mem-4: a purge removes the deleted notes and nothing else
                check_notes(&db, &model).await?;
            }
            Ok(())
        })?;
    }
}

// ---------------------------------------------------------------- deleted Bots

const DAY: i64 = 24 * 3600 * 1000;
const NOW: i64 = 1_800_000_000_000;

#[derive(Debug, Clone)]
enum BotOp {
    Create,
    Delete(usize),
    Restore(usize),
    /// Pretend the Bot was deleted this many days before `NOW`.
    Age(usize, i64),
    Purge,
}

fn bot_op() -> impl Strategy<Value = BotOp> {
    prop_oneof![
        2 => Just(BotOp::Create),
        2 => (0usize..6).prop_map(BotOp::Delete),
        2 => (0usize..6).prop_map(BotOp::Restore),
        3 => (0usize..6, 0i64..60).prop_map(|(i, d)| BotOp::Age(i, d)),
        2 => Just(BotOp::Purge),
    ]
}

fn new_bot(n: usize) -> NewBot {
    let name = format!("bot-{n}");
    NewBot {
        name: name.clone(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(&name),
        pinned: true,
        sort: None,
        group_id: None,
    }
}

async fn bot_step(
    db: &Db,
    m: &mut BTreeMap<i64, Option<i64>>,
    ids: &mut Vec<i64>,
    op: &BotOp,
) -> Result<(), TestCaseError> {
    let pick = |i: usize, ids: &[i64]| (!ids.is_empty()).then(|| ids[i % ids.len()]);
    match op {
        BotOp::Create => {
            let b = db.create_bot(new_bot(ids.len())).await.map_err(failed)?;
            ids.push(b.id);
            m.insert(b.id, None);
        }
        BotOp::Delete(i) => {
            if let Some(id) = pick(*i, ids).filter(|id| m.contains_key(id)) {
                let done = db.delete_bot(id).await.map_err(failed)?;
                prop_assert_eq!(done, m[&id].is_none());
                if m[&id].is_none() {
                    // the stamp of a delete is "now"; the test moves it to a day it picks
                    m.insert(id, Some(NOW));
                    db.write(move |c| {
                        Ok(c.execute("UPDATE bots SET deleted_ms = ?1 WHERE id = ?2", [NOW, id])?)
                    })
                    .await
                    .map_err(failed)?;
                }
            }
        }
        BotOp::Restore(i) => {
            if let Some(id) = pick(*i, ids) {
                let back = db.restore_bot(id).await.map_err(failed)?;
                // INV-purge-4: a deleted Bot can be restored until it is purged, not after
                prop_assert_eq!(back.is_some(), m.get(&id).is_some_and(Option::is_some));
                if back.is_some() {
                    m.insert(id, None);
                }
            }
        }
        BotOp::Age(i, days) => {
            if let Some(id) = pick(*i, ids).filter(|id| m.get(id).is_some_and(Option::is_some)) {
                let at = NOW - days * DAY;
                m.insert(id, Some(at));
                db.write(move |c| {
                    Ok(c.execute("UPDATE bots SET deleted_ms = ?1 WHERE id = ?2", [at, id])?)
                })
                .await
                .map_err(failed)?;
            }
        }
        BotOp::Purge => {
            let before = NOW - 30 * DAY;
            let gone = db.purge_deleted_bots(NOW).await.map_err(failed)?;
            let doomed: Vec<i64> = m
                .iter()
                .filter(|(_, d)| d.is_some_and(|d| d < before))
                .map(|(id, _)| *id)
                .collect();
            prop_assert_eq!(gone, doomed.len());
            doomed.iter().for_each(|id| {
                m.remove(id);
            });
        }
    }
    Ok(())
}

proptest! {
    // INV-purge-4, INV-purge-5
    #[test]
    fn deleted_bots_stay_restorable_for_30_days_then_go(ops in prop::collection::vec(bot_op(), 1..30)) {
        run(async {
            let db = Db::open(&temp_dir("inv-bots")).map_err(failed)?;
            let (mut model, mut ids) = (BTreeMap::new(), Vec::new());
            for op in &ops {
                bot_step(&db, &mut model, &mut ids, op).await?;
                // INV-purge-5: the live list and the deleted list are exactly the model's, and a
                // Bot purged is gone from both
                let live: Vec<i64> = db.list_bots(false).await.map_err(failed)?.iter().map(|b| b.id).collect();
                let dead: Vec<i64> = db.list_bots(true).await.map_err(failed)?.iter().map(|b| b.id).collect();
                let want = |deleted: bool| -> Vec<i64> { model.iter().filter(|(_, d)| d.is_some() == deleted).map(|(id, _)| *id).collect() };
                let (mut live, mut dead) = (live, dead);
                live.sort_unstable();
                dead.sort_unstable();
                prop_assert_eq!(live, want(false));
                prop_assert_eq!(dead, want(true));
            }
            Ok(())
        })?;
    }
}
