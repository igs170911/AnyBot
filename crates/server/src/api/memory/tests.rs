//! Tests of the memory page's API.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn put(c: &mut Client, path: &str, body: serde_json::Value) -> crate::test_support::Reply {
    c.send(Method::PUT, path, Some(body), &[]).await
}

#[tokio::test]
async fn memory_needs_login() {
    let mut c = Client::fresh("memory_login");
    assert_eq!(c.get("/api/memory").await.status, StatusCode::UNAUTHORIZED);
}

// FR-mem-31
#[tokio::test]
async fn the_list_has_stats_and_filters_by_kind_pin_and_search() {
    let mut c = login("memory_list").await;
    for (title, kind, pinned, body) in [
        (
            "王小明",
            "person",
            true,
            "A 公司負責合約，電話 0988-111-222",
        ),
        ("官網改版", "project", false, "九月上線，負責人 [[王小明]]"),
    ] {
        let r = c
            .post(
                "/api/memory",
                json!({"title": title, "kind": kind, "pinned": pinned, "body": body}),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    }
    let all = c.get("/api/memory").await;
    assert_eq!(all.json["stats"]["notes"], 2);
    assert_eq!(all.json["stats"]["pinned"], 1);
    assert!(all.json["stats"]["pinned_tokens"].as_i64().unwrap() > 0);
    assert_eq!(all.json["notes"].as_array().unwrap().len(), 2);
    let kind = c.get("/api/memory?kind=project").await;
    assert_eq!(kind.json["notes"][0]["title"], "官網改版");
    let pinned = c.get("/api/memory?pinned=true").await;
    assert_eq!(pinned.json["notes"][0]["title"], "王小明");
    // simplified text finds the traditional note (NFR-mem-8)
    let found = c
        .get("/api/memory?q=%E8%81%94%E7%B3%BB%E7%94%B5%E8%AF%9D")
        .await;
    assert!(found.json["notes"].as_array().unwrap().is_empty());
    let found = c.get("/api/memory?q=%E7%94%B5%E8%AF%9D").await;
    assert_eq!(found.json["notes"][0]["title"], "王小明");
}

// FR-mem-32
#[tokio::test]
async fn a_note_shows_chunks_backlinks_and_versions_with_their_differences() {
    let mut c = login("memory_note").await;
    let a = c
        .post(
            "/api/memory",
            json!({"title": "王小明", "body": "電話 0988\n"}),
        )
        .await;
    let id = a.json["id"].as_i64().unwrap();
    c.post(
        "/api/memory",
        json!({"title": "A 公司", "body": "聯絡人 [[王小明]]"}),
    )
    .await;
    let r = put(
        &mut c,
        &format!("/api/memory/{id}"),
        json!({"body": "電話 0912\n"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let n = c.get(&format!("/api/memory/{id}")).await;
    assert_eq!(n.json["note"]["body"], "電話 0912\n");
    assert_eq!(n.json["chunks"].as_array().unwrap().len(), 1);
    assert_eq!(n.json["backlinks"][0]["title"], "A 公司");
    let versions = n.json["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2, "newest first");
    assert_eq!(versions[0]["author"], "user");
    let ops: Vec<&str> = versions[0]["diff"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["op"].as_str().unwrap())
        .collect();
    assert_eq!(ops, ["-", "+"]);
    assert_eq!(
        c.get("/api/memory/9999").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn delete_restore_and_the_recently_deleted_filter() {
    let mut c = login("memory_delete").await;
    let a = c
        .post("/api/memory", json!({"title": "甲", "body": "x"}))
        .await;
    let id = a.json["id"].as_i64().unwrap();
    assert_eq!(
        c.post(&format!("/api/memory/{id}/delete"), json!({}))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(c.get("/api/memory").await.json["stats"]["deleted"], 1);
    let gone = c.get("/api/memory?deleted=true").await;
    assert_eq!(gone.json["notes"][0]["id"], id);
    c.post(&format!("/api/memory/{id}/restore"), json!({}))
        .await;
    assert_eq!(c.get("/api/memory").await.json["notes"][0]["id"], id);
}

#[tokio::test]
async fn a_bad_title_a_taken_title_and_a_bad_scope_are_refused() {
    let mut c = login("memory_bad").await;
    let r = c
        .post("/api/memory", json!({"title": " ", "body": "x"}))
        .await;
    assert_eq!(r.json["code"], "note_title");
    c.post("/api/memory", json!({"title": "甲", "body": "x"}))
        .await;
    let r = c
        .post("/api/memory", json!({"title": "甲", "body": "y"}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = c
        .post(
            "/api/memory",
            json!({"title": "乙", "bot": 9999, "body": "y"}),
        )
        .await;
    assert_eq!(r.json["code"], "note_scope");
}

// FR-mem-34
#[tokio::test]
async fn alike_notes_are_suggested_and_merging_folds_one_into_the_other() {
    let mut c = login("memory_suggest").await;
    let a = c
        .post(
            "/api/memory",
            json!({"title": "王小明", "body": "A 公司負責合約，電話 0988-111-222"}),
        )
        .await;
    let b = c
        .post(
            "/api/memory",
            json!({"title": "王小明二", "body": "A 公司負責合約，電話 0988-111-222"}),
        )
        .await;
    let s = c.get("/api/memory/suggestions").await;
    assert_eq!(s.json["similar"].as_array().unwrap().len(), 1);
    let m = c
        .post(
            "/api/memory/merge",
            json!({"keep": a.json["id"], "drop": b.json["id"]}),
        )
        .await;
    assert_eq!(m.status, StatusCode::OK);
    assert_eq!(
        c.get("/api/memory").await.json["notes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        c.get("/api/memory/suggestions").await.json["similar"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

// FR-mem-34
#[tokio::test]
async fn keeping_both_of_an_alike_pair_stops_suggesting_it() {
    let mut c = login("memory_keep").await;
    let body = json!({"body": "A 公司負責合約，電話 0988-111-222"});
    let mk = |t: &str| {
        let mut b = body.clone();
        b["title"] = json!(t);
        b
    };
    let a = c.post("/api/memory", mk("王小明")).await;
    let b = c.post("/api/memory", mk("王小明二")).await;
    assert_eq!(
        c.get("/api/memory/suggestions").await.json["similar"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let k = c
        .post(
            "/api/memory/keep",
            json!({"a": b.json["id"], "b": a.json["id"]}),
        )
        .await;
    assert_eq!(k.status, StatusCode::OK);
    assert!(
        c.get("/api/memory/suggestions").await.json["similar"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

// FR-mem-31
#[tokio::test]
async fn a_note_for_a_bot_is_its_own_and_the_scope_filter_tells_them_from_the_shared_ones() {
    let mut c = login("memory_scope").await;
    let bot = c.post("/api/bots", json!({"name": "甲Bot"})).await.json["id"].clone();
    let other = c.post("/api/bots", json!({"name": "乙Bot"})).await.json["id"].clone();
    c.post(
        "/api/memory",
        json!({"title": "共用", "body": "大家都知道"}),
    )
    .await;
    let own = c
        .post(
            "/api/memory",
            json!({"title": "自己的", "body": "只有甲知道", "bot": bot}),
        )
        .await;
    assert_eq!(own.json["scope"], "bot");
    assert_eq!(own.json["owner_bot"], bot);
    let titles = |r: &crate::test_support::Reply| -> Vec<String> {
        r.json["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["title"].as_str().unwrap().to_owned())
            .collect()
    };
    let r = c.get(&format!("/api/memory?scope=bot&bot={bot}")).await;
    assert_eq!(titles(&r), vec!["自己的"]);
    assert!(titles(&c.get(&format!("/api/memory?scope=bot&bot={other}")).await).is_empty());
    assert_eq!(titles(&c.get("/api/memory?scope=all").await), vec!["共用"]);
    assert_eq!(titles(&c.get("/api/memory?scope=any").await).len(), 2);
}

// FR-mem-31, FR-mem-34
#[tokio::test]
async fn the_totals_and_suggestions_follow_the_scope() {
    let mut c = login("memory_scope").await;
    let bot = c
        .post("/api/bots", json!({"name": "甲", "kind": "bot"}))
        .await;
    let bot = bot.json["id"].as_i64().unwrap_or(1);
    let same = "A 公司負責合約，電話 0988-111-222";
    for (title, owner) in [
        ("王小明", Some(bot)),
        ("王小明二", Some(bot)),
        ("咖啡", None),
    ] {
        let r = c
            .post(
                "/api/memory",
                json!({"title": title, "body": if owner.is_some() { same } else { "喜歡手沖" }, "bot": owner}),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    }
    let own = c.get(&format!("/api/memory?scope=bot&bot={bot}")).await;
    let shared = c.get("/api/memory?scope=all").await;
    assert_eq!(own.json["stats"]["notes"], 2);
    assert_eq!(shared.json["stats"]["notes"], 1);
    let own = c
        .get(&format!("/api/memory/suggestions?scope=bot&bot={bot}"))
        .await;
    let shared = c.get("/api/memory/suggestions?scope=all").await;
    assert_eq!(own.json["similar"].as_array().unwrap().len(), 1);
    assert!(shared.json["similar"].as_array().unwrap().is_empty());
}

// INV-note-2
#[tokio::test]
async fn note_update_enforces_expected_revision_and_exports_portable_markdown() {
    let mut c = login("memory_rev_export").await;
    let created = c
        .post(
            "/api/memory",
            json!({"title": "Architecture", "body": "Initial decision"}),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK);
    let id = created.json["id"].as_i64().unwrap();

    // Stale expected_revision is rejected with 409 Conflict
    let clash = put(
        &mut c,
        &format!("/api/memory/{id}"),
        json!({"body": "Conflicting edit", "expected_revision": 99}),
    )
    .await;
    assert_eq!(clash.status, StatusCode::CONFLICT);

    // Matching expected_revision succeeds
    let detail = c.get(&format!("/api/memory/{id}")).await;
    let rev = detail.json["note"]["revision"].as_u64().unwrap();
    let ok = put(
        &mut c,
        &format!("/api/memory/{id}"),
        json!({"body": "Updated decision", "expected_revision": rev}),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);

    // Portable Markdown export contains YAML frontmatter and summary
    let exported = c.get(&format!("/api/memory/{id}/export")).await;
    assert_eq!(exported.status, StatusCode::OK);
    let md = exported.json["markdown"].as_str().unwrap();
    assert!(md.starts_with("---\n"));
    assert!(md.contains("schema_version: 1"));
    assert!(md.contains("# Summary\nUpdated decision"));
}

#[tokio::test]
async fn save_as_note_from_chat_links_source_and_supports_search_update_export() {
    let mut c = login("memory_w4_e2e").await;
    // 1. Save as note with chat provenance (source_thread_id + source_event_seq)
    let created = c
        .post(
            "/api/memory",
            json!({
                "title": "Q4 Launch Checklist",
                "body": "Verify DNS cutover and SSL cert renewal.",
                "source_thread_id": 42,
                "source_event_seq": 108
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.json);
    let id = created.json["id"].as_i64().unwrap();

    // 2. Search finds the saved note in the workspace
    let found = c.get("/api/memory?q=DNS").await;
    assert_eq!(found.status, StatusCode::OK);
    let items = found.json["notes"].as_array().unwrap();
    assert!(items.iter().any(|n| n["id"].as_i64() == Some(id)));

    // 3. Detail includes revision and provenance
    let detail = c.get(&format!("/api/memory/{id}")).await;
    assert_eq!(detail.status, StatusCode::OK);
    let rev = detail.json["note"]["revision"].as_u64().unwrap();
    assert_eq!(rev, 1);

    assert_eq!(detail.json["chunks"][0]["sources"][0]["thread_id"], 42);
    assert_eq!(detail.json["chunks"][0]["sources"][0]["seq"], 108);

    // 4. Optimistic update advances revision and exports portable Markdown
    let updated = put(
        &mut c,
        &format!("/api/memory/{id}"),
        json!({
            "body": "Verify DNS cutover, SSL cert renewal, and smoke tests.",
            "expected_revision": rev
        }),
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    let exported = c.get(&format!("/api/memory/{id}/export")).await;
    assert_eq!(exported.status, StatusCode::OK);
    let md = exported.json["markdown"].as_str().unwrap();
    assert!(md.contains("smoke tests"));
    assert!(md.contains(r#"source_refs: ["event:108"]"#), "{md}");
}
