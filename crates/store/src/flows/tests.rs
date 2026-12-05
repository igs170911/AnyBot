//! Tests of workflows and their versions.

use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Db, NewEvent, VERSIONS_KEPT};

fn graph(n: u32) -> String {
    json!({ "nodes": [{ "id": 1, "type": "trigger" }], "edges": [], "notes": [], "n": n })
        .to_string()
}

#[tokio::test]
async fn a_workflow_is_made_saved_listed_and_deleted() {
    let db = Db::open(&temp_dir("flows-crud")).unwrap();
    let f = db.create_flow(" 晨報 ", &graph(0)).await.unwrap();
    assert_eq!(f.name, "晨報");
    let saved = db
        .save_flow(f.id, "晨報2", &graph(1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (saved.name.as_str(), saved.graph.as_str()),
        ("晨報2", graph(1).as_str())
    );
    assert_eq!(db.list_flows().await.unwrap().len(), 1);
    assert!(db.delete_flow(f.id).await.unwrap());
    assert!(!db.delete_flow(f.id).await.unwrap());
    assert!(db.undelete_flow(f.id).await.unwrap());
    assert!(db.get_flow(f.id).await.unwrap().is_some());
    assert!(!db.undelete_flow(f.id).await.unwrap());
    assert!(db.delete_flow(f.id).await.unwrap());
    assert!(db.get_flow(f.id).await.unwrap().is_none());
    assert!(db.save_flow(f.id, "x", "{}").await.unwrap().is_none());
    let kinds: Vec<String> = db
        .read_since(0, 50)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.kind)
        .filter(|k| k == "flow.changed")
        .collect();
    assert_eq!(
        kinds.len(),
        5,
        "made, saved, deleted, brought back, deleted again are told to other tabs"
    );
}

// FR-wf-24
#[tokio::test]
async fn versions_are_kept_once_each_up_to_thirty_and_restore_keeps_the_current_one() {
    let db = Db::open(&temp_dir("flows-versions")).unwrap();
    let f = db.create_flow("w", &graph(0)).await.unwrap();
    let v1 = db.keep_flow_version(f.id, "idle").await.unwrap().unwrap();
    assert_eq!(
        db.keep_flow_version(f.id, "run").await.unwrap(),
        Some(v1),
        "the same is not kept twice"
    );
    for n in 1..=40 {
        db.save_flow(f.id, "w", &graph(n)).await.unwrap();
        db.keep_flow_version(f.id, "bot").await.unwrap();
    }
    let vs = db.flow_versions(f.id).await.unwrap();
    assert_eq!(vs.len() as i64, VERSIONS_KEPT);
    assert_eq!(vs[0].graph, graph(40));
    let back = vs[5].clone();
    db.save_flow(f.id, "w", &graph(41)).await.unwrap();
    let now = db
        .restore_flow_version(f.id, back.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(now.graph, back.graph);
    let after = db.flow_versions(f.id).await.unwrap();
    assert_eq!(after[0].reason, "restore");
    assert_eq!(
        after[0].graph,
        graph(41),
        "what it held before restoring is kept"
    );
    assert!(
        db.restore_flow_version(f.id, 99_999)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        db.get_flow_version(back.id).await.unwrap().unwrap().flow_id,
        f.id
    );
}

// FR-wf-24, FR-wf-18
#[tokio::test]
async fn a_version_an_unfinished_run_uses_is_not_dropped() {
    let db = Db::open(&temp_dir("flows-versions-in-use")).unwrap();
    let f = db.create_flow("w", &graph(0)).await.unwrap();
    let used = db.keep_flow_version(f.id, "run").await.unwrap().unwrap();
    let body = json!({ "flow_id": f.id, "state": "running", "by": "manual", "version_id": used });
    db.append(NewEvent::new("flow.run", "user", body.to_string()))
        .await
        .unwrap();
    for n in 1..=35 {
        db.save_flow(f.id, "w", &graph(n)).await.unwrap();
        db.keep_flow_version(f.id, "idle").await.unwrap();
    }
    assert!(db.get_flow_version(used).await.unwrap().is_some());
    assert_eq!(
        db.flow_versions(f.id).await.unwrap().len() as i64,
        VERSIONS_KEPT + 1
    );
}

// FR-wf-22: a Bot's change names the Bot, its conversation and what it touched
#[tokio::test]
async fn a_bots_change_says_who_and_what_it_touched() {
    let db = Db::open(&temp_dir("flows-by")).unwrap();
    let by = crate::FlowBy {
        bot_id: 3,
        thread_id: 9,
        touched: vec![2, 5],
    };
    let f = db
        .create_flow_by("晨報", &graph(0), Some(by.clone()))
        .await
        .unwrap();
    db.save_flow_by(f.id, "晨報", &graph(1), Some(by))
        .await
        .unwrap()
        .unwrap();
    db.save_flow(f.id, "晨報", &graph(2))
        .await
        .unwrap()
        .unwrap();
    let evs: Vec<_> = db
        .read_since(0, 50)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.kind == "flow.changed")
        .collect();
    assert_eq!(evs.len(), 3);
    for e in &evs[..2] {
        assert_eq!((e.data.bot_id, e.data.thread_id), (Some(3), Some(9)));
        assert_eq!(e.data.actor, "bot");
        let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
        assert_eq!(b["touched"], json!([2, 5]));
    }
    assert_eq!(evs[2].data.actor, "user");
    assert_eq!(evs[2].data.bot_id, None);
}
