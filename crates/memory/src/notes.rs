//! Writing notes: a text becomes chunks, links and a stored version; the index is rebuilt from the versions (FR-mem-1..3, 9).

use anybot_store::{ChunkIn, Db, MemNote, MemSave, Origin};

use crate::chunk;
use crate::text;

/// The kinds of a note (FR-mem-1): person, project, topic, journal.
pub const KINDS: [&str; 4] = ["person", "project", "topic", "journal"];

/// Longest title, in characters.
pub const MAX_TITLE: usize = 80;

/// What can go wrong writing a note.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The database refused.
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    /// No such note.
    #[error("no note {0}")]
    NoNote(i64),
    /// No such chunk.
    #[error("no chunk {0}")]
    NoChunk(i64),
    /// The kind is not one of [`KINDS`].
    #[error("bad kind {0}")]
    BadKind(String),
    /// The title is empty or too long.
    #[error("bad title")]
    BadTitle,
    /// Another live note of the same owner has this title.
    #[error("title taken by note {0}")]
    TitleTaken(i64),
}

/// Result alias of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// A note to write (see [`anybot_store::MemSave`] for the fields).
#[derive(Debug, Clone, Default)]
pub struct NoteWrite {
    /// The note to change; `None` makes a new one.
    pub note_id: Option<i64>,
    /// Title; needed for a new note.
    pub title: Option<String>,
    /// Kind.
    pub kind: Option<String>,
    /// `bot` or `all`.
    pub scope: Option<String>,
    /// Owner Bot of a new note.
    pub owner_bot: Option<i64>,
    /// Pinned.
    pub pinned: Option<bool>,
    /// The whole text.
    pub body: String,
    /// `user` or `bot` (a new note).
    pub made_by: String,
    /// `user` or `bot:<id>`.
    pub author: String,
    /// The message it came from.
    pub from: Option<Origin>,
}

/// The chunks (with their index text) and links of a note's text.
pub fn build(title: &str, body: &str) -> (Vec<ChunkIn>, Vec<String>) {
    let chunks = chunk::split(title, body)
        .into_iter()
        .map(|p| ChunkIn {
            index: text::index_text(&[title, &p.heading, &p.body]),
            heading: p.heading,
            stale: p.stale,
            body: p.body,
        })
        .collect();
    (chunks, chunk::links(body))
}

fn checked_title(title: &str) -> Result<String> {
    let t = title.trim();
    if t.is_empty() || t.chars().count() > MAX_TITLE || t.contains('\n') {
        return Err(Error::BadTitle);
    }
    Ok(t.to_owned())
}

/// Write a note: a new one or a new text of an old one. Returns it as stored.
pub async fn save(db: &Db, w: NoteWrite) -> Result<MemNote> {
    if let Some(k) = &w.kind
        && !KINDS.contains(&k.as_str())
    {
        return Err(Error::BadKind(k.clone()));
    }
    let title = w.title.as_deref().map(checked_title).transpose()?;
    let current = match w.note_id {
        Some(id) => Some(db.memory_note(id).await?.ok_or(Error::NoNote(id))?),
        None => None,
    };
    let shown = match (&title, &current) {
        (Some(t), _) => t.clone(),
        (None, Some(n)) => n.title.clone(),
        (None, None) => return Err(Error::BadTitle),
    };
    if let Some(t) = &title
        && let Some(other) = db
            .memory_find(
                t,
                w.owner_bot.or(current.as_ref().and_then(|n| n.owner_bot)),
            )
            .await?
        && Some(other.id) != w.note_id
        && other.owner_bot == w.owner_bot.or(current.as_ref().and_then(|n| n.owner_bot))
    {
        return Err(Error::TitleTaken(other.id));
    }
    let (chunks, links) = build(&shown, &w.body);
    Ok(db
        .memory_save(MemSave {
            note_id: w.note_id,
            title,
            kind: w.kind,
            scope: w.scope,
            owner_bot: w.owner_bot,
            pinned: w.pinned,
            body: w.body,
            made_by: w.made_by,
            author: w.author,
            from: w.from,
            new_version: true,
            chunks,
            links,
        })
        .await?)
}

async fn all_notes(db: &Db) -> Result<Vec<MemNote>> {
    let mut all = db.memory_list(anybot_store::MemFilter::default()).await?;
    all.extend(
        db.memory_list(anybot_store::MemFilter {
            deleted: true,
            ..Default::default()
        })
        .await?,
    );
    Ok(all)
}

/// Write the chunks and links of a note again; its text and versions stay as they are.
async fn index_again(db: &Db, n: &MemNote, chunks: Vec<ChunkIn>, links: Vec<String>) -> Result<()> {
    db.memory_save(MemSave {
        note_id: Some(n.id),
        title: None,
        kind: None,
        scope: None,
        owner_bot: None,
        pinned: None,
        body: n.body.clone(),
        made_by: n.by.clone(),
        author: "user".into(),
        from: None,
        new_version: false,
        chunks,
        links,
    })
    .await?;
    Ok(())
}

/// Make the chunks, links and index of every note again from its latest version
/// (FR-mem-9); how many notes.
pub async fn rebuild(db: &Db) -> Result<usize> {
    db.memory_clear_index().await?;
    let all = all_notes(db).await?;
    for n in &all {
        let (chunks, links) = build(&n.title, &n.body);
        index_again(db, n, chunks, links).await?;
    }
    Ok(all.len())
}

/// Cut again the notes that an earlier version of AnyBot cut elsewhere (in the middle of a link, INV-mem-10); how many.
pub async fn recut(db: &Db) -> Result<usize> {
    let mut done = 0;
    for n in all_notes(db).await? {
        let (chunks, links) = build(&n.title, &n.body);
        let now = db.memory_chunks(n.id).await?;
        let same = now.len() == chunks.len()
            && now
                .iter()
                .zip(&chunks)
                .all(|(a, b)| (&a.body, &a.heading, a.stale) == (&b.body, &b.heading, b.stale));
        if !same {
            index_again(db, &n, chunks, links).await?;
            done += 1;
        }
    }
    Ok(done)
}

/// What to do to one chunk.
#[derive(Debug, Clone)]
pub enum Edit {
    /// Write this text in its place.
    Replace(String),
    /// Mark it 「（以前）」.
    Stale,
    /// Keep it marked 「（以前）」 and put this text before it.
    Supersede(String),
    /// Take it out of the note.
    Remove,
}

/// Change one chunk of a note; the note as it is now (a note left with no text is deleted).
pub async fn edit_chunk(
    db: &Db,
    chunk_id: i64,
    edit: Edit,
    author: &str,
    from: Option<Origin>,
) -> Result<MemNote> {
    let c = db
        .memory_chunk(chunk_id)
        .await?
        .ok_or(Error::NoChunk(chunk_id))?;
    let note = db
        .memory_note(c.note_id)
        .await?
        .ok_or(Error::NoNote(c.note_id))?;
    let new = match edit {
        Edit::Replace(t) => t.trim().to_owned(),
        Edit::Stale => chunk::mark_stale(&c.body),
        Edit::Supersede(t) => chunk::supersede(&c.body, &t),
        Edit::Remove => String::new(),
    };
    let body = note.body.replacen(&c.body, &new, 1);
    let body = body.trim().to_owned();
    if body.is_empty() {
        db.memory_delete(note.id).await?;
        return db.memory_note(note.id).await?.ok_or(Error::NoNote(note.id));
    }
    save(
        db,
        NoteWrite {
            note_id: Some(note.id),
            body,
            made_by: note.by,
            author: author.to_owned(),
            from,
            ..NoteWrite::default()
        },
    )
    .await
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
