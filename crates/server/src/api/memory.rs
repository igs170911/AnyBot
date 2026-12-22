//! `/api/memory`: the memory page — the notes list and search, one note with its chunks, sources, links and versions, editing, deleting and tidying (FR-mem-31, 32, 34).

#[cfg(test)]
mod tests;

use anybot_core::note_export::{ExportableNote, check_expected_revision, to_portable_markdown};
use anybot_memory::always::{Always, BUDGET, left_out};
use anybot_memory::notes::{self, NoteWrite};
use anybot_memory::search::{self, Ask};
use anybot_memory::{diff, now_ms, suggest};
use anybot_store::{MemFilter, MemNote, Origin};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Most notes the list answers with.
const LIST_MAX: usize = 500;
/// Most chunks a search of the list looks at.
const FOUND_MAX: usize = 60;
/// Notes 「意思相近」 lists (FR-mem-32).
const SIMILAR: usize = 5;
/// Longest preview of a note, in characters.
const PREVIEW: usize = 90;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/memory", get(list).post(create))
        .route("/memory/suggestions", get(suggestions))
        .route("/memory/merge", post(merge))
        .route("/memory/keep", post(keep))
        .route("/memory/{id}", get(one).put(change))
        .route("/memory/{id}/export", get(export_markdown))
        .route("/memory/{id}/delete", post(delete))
        .route("/memory/{id}/restore", post(restore))
}

fn map_error(e: notes::Error) -> ApiError {
    match e {
        notes::Error::NoNote(_) | notes::Error::NoChunk(_) => ApiError::missing("not_found_note"),
        notes::Error::BadKind(_) => ApiError::bad("bad_kind"),
        notes::Error::BadTitle => ApiError::bad("note_title"),
        notes::Error::TitleTaken(_) => ApiError::clash("note_taken"),
        notes::Error::Store(e) => e.into(),
    }
}

/// The first line of text of a note, without heading marks.
fn preview(body: &str) -> String {
    let line = body
        .lines()
        .map(|l| l.trim().trim_start_matches('#').trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    line.chars().take(PREVIEW).collect()
}

fn summary(n: &MemNote) -> Value {
    json!({
        "id": n.id, "title": n.title, "kind": n.kind, "scope": n.scope,
        "owner_bot": n.owner_bot, "by": n.by, "pinned": n.pinned, "uses": n.uses,
        "used_ms": n.used_ms, "created_ms": n.created_ms, "updated_ms": n.updated_ms,
        "deleted_ms": n.deleted_ms, "chunks": n.chunks, "preview": preview(&n.body),
    })
}

#[derive(Deserialize)]
struct ListQuery {
    kind: Option<String>,
    scope: Option<String>,
    pinned: Option<bool>,
    by: Option<String>,
    deleted: Option<bool>,
    q: Option<String>,
    /// Only what this Bot sees; with `scope=bot` only what is its own.
    bot: Option<i64>,
}

async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let keep = |s: Option<String>| s.filter(|s| !s.is_empty() && s != "all");
    // `scope` is `bot` (a Bot's own), `all` (shared, 「關於你」) or `any`
    let scope = q.scope.filter(|s| !s.is_empty() && s != "any");
    let mut notes = db
        .memory_list(MemFilter {
            kind: keep(q.kind),
            scope: scope.clone(),
            pinned: q.pinned,
            by: keep(q.by),
            deleted: q.deleted.unwrap_or(false),
            bot: q.bot,
        })
        .await?;
    let word = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(word) = word {
        let ask = Ask {
            bot: q.bot,
            limit: FOUND_MAX,
            now_ms: now_ms(),
        };
        let found = search::search(db, Some(state.meaning()), word, ask)
            .await
            .map_err(map_error)?;
        let order: Vec<i64> = found.iter().map(|f| f.hit.chunk.note_id).collect();
        let lower = word.to_lowercase();
        notes.retain(|n| order.contains(&n.id) || n.title.to_lowercase().contains(&lower));
        notes.sort_by_key(|n| {
            order
                .iter()
                .position(|id| *id == n.id)
                .unwrap_or(usize::MAX)
        });
    }
    notes.truncate(LIST_MAX);
    let stats = db.memory_stats(q.bot, scope.clone()).await?;
    // what a Bot has with it every turn: its own pinned ones and what all Bots share
    let pinned_tokens = Always::of(db, q.bot.unwrap_or(0)).await.wanted();
    let left = left_out(db, q.bot).await;
    let rows: Vec<Value> = notes
        .iter()
        .map(|n| {
            let mut v = summary(n);
            v["left_out"] = json!(left.contains(&n.id));
            v
        })
        .collect();
    Ok(Json(json!({
        "stats": {
            "notes": stats.notes, "chunks": stats.chunks, "pinned": stats.pinned,
            "deleted": stats.deleted, "pinned_tokens": pinned_tokens,
            "pinned_budget": BUDGET,
            "meaning": crate::api::memory_probe::meaning_json(state.meaning()),
        },
        "notes": rows,
    })))
}

async fn one(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let note = db
        .memory_note(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_note"))?;
    let chunks = db.memory_chunks(id).await?;
    let sources = db
        .memory_sources(chunks.iter().map(|c| c.id).collect())
        .await?;
    let chunks: Vec<Value> = chunks
        .iter()
        .map(|c| {
            let from: Vec<Value> = sources
                .iter()
                .filter(|s| s.chunk_id == c.id)
                .map(
                    |s| json!({"seq": s.message_seq, "thread_id": s.thread_id, "bot_id": s.bot_id}),
                )
                .collect();
            json!({"id": c.id, "idx": c.idx, "heading": c.heading, "body": c.body,
                   "stale": c.stale, "sources": from})
        })
        .collect();
    let mut versions = db.memory_versions(id).await?;
    versions.sort_by_key(|v| v.id);
    let mut before = "";
    let mut shown = Vec::new();
    for v in &versions {
        let lines: Vec<Value> = diff::lines(before, &v.body)
            .into_iter()
            .map(|l| json!({"op": l.op.to_string(), "text": l.text}))
            .collect();
        shown.push(json!({"id": v.id, "body": v.body, "author": v.author,
            "message_seq": v.message_seq, "created_ms": v.created_ms, "diff": lines}));
        before = &v.body;
    }
    shown.reverse();
    let links: Vec<Value> = db
        .memory_links(id)
        .await?
        .iter()
        .map(|l| json!({"title": l.title, "target": l.target}))
        .collect();
    let backlinks: Vec<Value> = db
        .memory_backlinks(id)
        .await?
        .iter()
        .map(|(id, title)| json!({"id": id, "title": title}))
        .collect();
    let mut similar = Vec::new();
    for (other, score) in state.meaning().similar_notes(id, SIMILAR) {
        if let Some(n) = db
            .memory_note(other)
            .await?
            .filter(|n| n.deleted_ms.is_none())
        {
            similar.push(json!({"id": n.id, "title": n.title, "kind": n.kind,
                "score": (f64::from(score) * 100.0).round() / 100.0}));
        }
    }
    let mut note_json = summary(&note);
    note_json["body"] = json!(note.body);
    note_json["revision"] = json!(versions.len().max(1));
    Ok(Json(json!({
        "note": note_json, "chunks": chunks, "versions": shown,
        "links": links, "backlinks": backlinks, "similar": similar,
    })))
}

#[derive(Deserialize)]
struct Body {
    title: Option<String>,
    kind: Option<String>,
    scope: Option<String>,
    pinned: Option<bool>,
    body: Option<String>,
    /// For a new note: the Bot it belongs to; without it the note is shared (「關於你」).
    bot: Option<i64>,
    /// Optimistic concurrency check for updates (M5 W-3, INV-note-2).
    expected_revision: Option<u64>,
    /// Optional chat provenance for "Save as note" (M5 U-9 / W-4).
    source_thread_id: Option<i64>,
    source_event_seq: Option<i64>,
}

async fn create(
    State(state): State<AppState>,
    Json(b): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let (scope, owner_bot) = match b.bot {
        Some(bot) => {
            let known = state.db().get_bot(bot).await?;
            if known.is_none_or(|k| k.kind != "bot") {
                return Err(ApiError::bad("note_scope"));
            }
            ("bot", Some(bot))
        }
        None => ("all", None),
    };
    let from = b.source_event_seq.map(|seq| Origin {
        seq,
        thread_id: b.source_thread_id,
        bot_id: owner_bot,
    });
    let n = notes::save(
        state.db(),
        NoteWrite {
            title: b.title,
            kind: b.kind,
            scope: Some(scope.into()),
            owner_bot,
            pinned: b.pinned,
            body: b.body.unwrap_or_default(),
            made_by: "user".into(),
            author: "user".into(),
            from,
            ..NoteWrite::default()
        },
    )
    .await
    .map_err(map_error)?;
    Ok(Json(summary(&n)))
}

async fn change(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(b): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let now = db
        .memory_note(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_note"))?;
    if b.scope.as_deref() == Some("bot") && now.owner_bot.is_none() {
        return Err(ApiError::bad("note_scope"));
    }
    if let Some(expected) = b.expected_revision {
        let versions = db.memory_versions(id).await?;
        let current = u64::try_from(versions.len().max(1)).unwrap_or(1);
        if let Err(err) = check_expected_revision(current, expected) {
            return Err(ApiError::conflict(err.to_string()));
        }
    }
    let n = notes::save(
        db,
        NoteWrite {
            note_id: Some(id),
            title: b.title,
            kind: b.kind,
            scope: b.scope,
            pinned: b.pinned,
            body: b.body.unwrap_or(now.body),
            made_by: now.by,
            author: "user".into(),
            ..NoteWrite::default()
        },
    )
    .await
    .map_err(map_error)?;
    Ok(Json(summary(&n)))
}

async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().memory_delete(id).await? {
        return Err(ApiError::missing("not_found_note"));
    }
    Ok(Json(json!({"ok": true})))
}

async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().memory_restore(id).await? {
        return Err(ApiError::clash("note_taken"));
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct ScopeQuery {
    scope: Option<String>,
    bot: Option<i64>,
}

async fn suggestions(
    State(state): State<AppState>,
    Query(q): Query<ScopeQuery>,
) -> Result<Json<Value>, ApiError> {
    let scope = q.scope.filter(|s| !s.is_empty() && s != "any");
    let s = suggest::suggest(state.db(), now_ms(), scope, q.bot)
        .await
        .map_err(map_error)?;
    let pair = |(a, b): &(MemNote, MemNote)| json!({"a": {"id": a.id, "title": a.title}, "b": {"id": b.id, "title": b.title}});
    Ok(Json(json!({
        "similar": s.similar.iter().map(pair).collect::<Vec<_>>(),
        "idle": s.idle.iter().map(|n| json!({"id": n.id, "title": n.title})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct Merge {
    keep: i64,
    drop: i64,
}

async fn merge(
    State(state): State<AppState>,
    Json(m): Json<Merge>,
) -> Result<Json<Value>, ApiError> {
    let n = suggest::merge(state.db(), m.keep, m.drop, "user")
        .await
        .map_err(map_error)?;
    Ok(Json(summary(&n)))
}

async fn keep(
    State(state): State<AppState>,
    Json(m): Json<Merge2>,
) -> Result<Json<Value>, ApiError> {
    suggest::keep_both(state.db(), m.a, m.b)
        .await
        .map_err(map_error)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Merge2 {
    a: i64,
    b: i64,
}

async fn export_markdown(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let note = db
        .memory_note(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_note"))?;
    let versions = db.memory_versions(id).await?;
    let revision = u64::try_from(versions.len().max(1)).unwrap_or(1);
    let links = db.memory_links(id).await?;
    let related = links.into_iter().map(|l| l.title).collect();
    let md = to_portable_markdown(&ExportableNote {
        id: format!("note-{id}"),
        title: note.title,
        kind: note.kind,
        status: if note.deleted_ms.is_some() {
            "deleted".into()
        } else {
            "active".into()
        },
        created_at: note.created_ms.to_string(),
        revision,
        tags: Vec::new(),
        // Edits can replace every chunk. Versions retain the original event.
        source_refs: versions
            .iter()
            .filter_map(|v| v.message_seq)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|seq| format!("event:{seq}"))
            .collect(),
        summary: note.body,
        evidence: Vec::new(),
        related,
        open_questions: Vec::new(),
    });
    Ok(Json(json!({
        "id": id,
        "revision": revision,
        "markdown": md,
    })))
}
