//! Tests for interactive pages storage, version history and soft deletion.

use crate::test_support::temp_dir;
use crate::{Db, PAGE_VERSIONS_KEPT, PageFilter, SavePage};

#[tokio::test]
async fn create_update_restore_and_delete_a_page() {
    let db = Db::open(&temp_dir("pages-crud")).unwrap();
    let p1 = db
        .save_page(SavePage {
            id: None,
            title: "Q4 Report".into(),
            summary: "Revenue overview".into(),
            code: "<ab-card title=\"Q4\">v1</ab-card>".into(),
            bot_id: None,
            thread_id: None,
        })
        .await
        .unwrap();
    assert!(p1.id.starts_with("p_"));
    assert_eq!(p1.version, 1);

    let p2 = db
        .save_page(SavePage {
            id: Some(p1.id.clone()),
            title: "Q4 Report Updated".into(),
            summary: String::new(),
            code: "<ab-card title=\"Q4\">v2</ab-card>".into(),
            bot_id: None,
            thread_id: None,
        })
        .await
        .unwrap();
    assert_eq!(p2.id, p1.id);
    assert_eq!(p2.version, 2);
    assert_eq!(p2.summary, "Revenue overview");

    let versions = db.list_page_versions(&p1.id).await.unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version, 2);
    assert_eq!(versions[1].version, 1);

    let restored = db.restore_page_version(&p1.id, 1).await.unwrap().unwrap();
    assert_eq!(restored.version, 3);
    assert_eq!(restored.title, "Q4 Report");
    assert!(restored.code.contains("v1"));

    let pinned = db
        .update_page_meta(&p1.id, Some("Pinned Q4".into()), Some(true))
        .await
        .unwrap()
        .unwrap();
    assert!(pinned.pinned);
    assert_eq!(pinned.title, "Pinned Q4");

    let list = db
        .list_pages(PageFilter {
            query: Some("pinned".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, p1.id);

    assert!(db.delete_page(&p1.id).await.unwrap());
    assert!(db.get_page(&p1.id).await.unwrap().is_none());
    assert!(
        db.list_pages(PageFilter::default())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn version_history_is_capped_to_kept_limit() {
    let db = Db::open(&temp_dir("pages-cap")).unwrap();
    let first = db
        .save_page(SavePage {
            id: None,
            title: "Live".into(),
            summary: String::new(),
            code: "v1".into(),
            bot_id: None,
            thread_id: None,
        })
        .await
        .unwrap();
    for i in 2..=(PAGE_VERSIONS_KEPT + 5) {
        db.save_page(SavePage {
            id: Some(first.id.clone()),
            title: "Live".into(),
            summary: String::new(),
            code: format!("v{i}"),
            bot_id: None,
            thread_id: None,
        })
        .await
        .unwrap();
    }
    let versions = db.list_page_versions(&first.id).await.unwrap();
    assert_eq!(versions.len() as i64, PAGE_VERSIONS_KEPT);
    assert_eq!(versions[0].version, PAGE_VERSIONS_KEPT + 5);
}
