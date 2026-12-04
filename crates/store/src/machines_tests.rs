//! Tests of the machine table, the pairing code and the machine of a conversation.

use super::*;
use crate::test_support::temp_dir;

// FR-mach-3
#[tokio::test]
async fn the_host_is_row_one_and_named_after_the_computer() {
    let db = Db::open(&temp_dir("machines-host")).unwrap();
    db.ensure_host_name("studio".into()).await.unwrap();
    db.ensure_host_name("other".into()).await.unwrap();
    let all = db.list_machines().await.unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].is_host && all[0].id == HOST_ID && all[0].name == "studio");
    assert!(!db.remove_machine(HOST_ID).await.unwrap());
    assert!(
        db.rename_machine(HOST_ID, "home".into(), "main".into())
            .await
            .unwrap()
    );
    assert_eq!(db.find_machine("MAIN").await.unwrap().unwrap().id, HOST_ID);
}

// FR-mach-4, NFR-mach-4
#[tokio::test]
async fn a_pair_code_is_used_once_runs_out_and_is_burnt_by_guesses() {
    let db = Db::open(&temp_dir("machines-code")).unwrap();
    assert_eq!(
        db.take_pair_code("123456", 0).await.unwrap(),
        Err(PairError::Closed)
    );
    let expires = db.open_pair_code("123456").await.unwrap();
    assert_eq!(
        db.take_pair_code("111111", now_ms()).await.unwrap(),
        Err(PairError::Wrong)
    );
    assert_eq!(db.take_pair_code("123456", now_ms()).await.unwrap(), Ok(()));
    assert_eq!(
        db.take_pair_code("123456", now_ms()).await.unwrap(),
        Err(PairError::Closed)
    );
    db.open_pair_code("654321").await.unwrap();
    assert_eq!(
        db.take_pair_code("654321", expires + 5_000).await.unwrap(),
        Err(PairError::Closed)
    );
    db.open_pair_code("222222").await.unwrap();
    for _ in 0..PAIR_MAX_FAILS {
        assert_eq!(
            db.take_pair_code("000000", now_ms()).await.unwrap(),
            Err(PairError::Wrong)
        );
    }
    assert_eq!(
        db.take_pair_code("222222", now_ms()).await.unwrap(),
        Err(PairError::Closed)
    );
}

// FR-mach-5, FR-mach-9, FR-mach-11
#[tokio::test]
async fn a_hand_is_kept_by_key_hash_and_removed_for_good() {
    let db = Db::open(&temp_dir("machines-hand")).unwrap();
    let key = hash_text("secret-key");
    let id = db
        .add_machine(
            "nas".into(),
            key.clone(),
            "AA:BB".into(),
            "{}".into(),
            "0.1.0".into(),
        )
        .await
        .unwrap();
    assert_eq!(db.machine_by_key(&key).await.unwrap().unwrap().id, id);
    db.set_machine_caps(id, "{\"os\":\"linux\"}".into(), "0.1.0".into(), true)
        .await
        .unwrap();
    assert!(db.get_machine(id).await.unwrap().unwrap().needs_update);
    db.touch_machine(id, 99).await.unwrap();
    assert_eq!(
        db.get_machine(id).await.unwrap().unwrap().last_seen_ms,
        Some(99)
    );
    assert_eq!(parse_machine_ref(&machine_ref(id)), Some(id));
    assert_eq!(parse_machine_ref("host"), Some(HOST_ID));
    assert_eq!(parse_machine_ref("*"), None);

    let bot = db
        .create_bot(crate::NewBot {
            name: "b".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("b"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    let thread = db.create_thread(bot).await.unwrap().unwrap().id;
    db.set_thread_machine(thread, Some(id)).await.unwrap();
    assert_eq!(db.thread_machine(thread).await.unwrap(), Some(id));
    assert!(db.remove_machine(id).await.unwrap());
    assert!(db.machine_by_key(&key).await.unwrap().is_none());
    assert_eq!(db.thread_machine(thread).await.unwrap(), None);
    assert!(db.find_machine("nas").await.unwrap().is_none());
}
