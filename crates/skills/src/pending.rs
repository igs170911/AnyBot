//! Every way a skill comes in ends here: the files are checked and kept as
//! 「waiting」, a card says what would happen, and only `install` (the user
//! pressing the button) puts it in the library (FR-skill-6, NFR-skill-5).

use anybot_store::{Db, NewPending, NewSkill, Pending, SkillFile, SkillRow, ViewCtx, hash_of};
use serde_json::{Value, json};

use crate::diff::{self, Change};
use crate::error::Result;
use crate::pack::{self, Incoming, Packed};

/// A waiting skill that nobody confirmed is thrown away after a day.
pub const KEEP_PENDING_MS: i64 = 24 * 3600 * 1000;

/// A skill with the same name is already in the library.
#[derive(Debug, Clone)]
pub struct Update {
    /// The skill that would get a new version.
    pub skill_id: i64,
    /// Its version now.
    pub from: i64,
    /// The version it would become.
    pub to: i64,
    /// What differs from the current version.
    pub changes: Vec<Change>,
}

/// What the confirm card shows.
#[derive(Debug, Clone)]
pub struct Card {
    /// The waiting skill.
    pub pending: Pending,
    /// Its files (path, bytes, whether it is a script).
    pub files: Vec<(String, usize, bool)>,
    /// Set when it would replace one with the same name.
    pub update: Option<Update>,
    /// The Bots that would know it once it is installed.
    pub bots: Vec<(i64, String)>,
}

impl Card {
    /// The card as the API sends it.
    pub fn to_json(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|(path, size, script)| json!({ "path": path, "size": size, "script": script }))
            .collect();
        let update = self.update.as_ref().map(|u| {
            let changes: Vec<Value> = u
                .changes
                .iter()
                .map(|c| json!({ "path": c.path, "kind": c.kind.word(), "lines": c.lines }))
                .collect();
            json!({ "skill_id": u.skill_id, "from": u.from, "to": u.to, "changes": changes })
        });
        let bots: Vec<Value> = self
            .bots
            .iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect();
        json!({
            "id": self.pending.id,
            "source": self.pending.source,
            "source_ref": self.pending.source_ref,
            "name": self.pending.name,
            "description": self.pending.description,
            "files": files,
            "scripts": self.files.iter().filter(|f| f.2).count(),
            "update": update,
            "bots": bots,
        })
    }
}

/// What was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// The skill's id.
    pub skill_id: i64,
    /// Its name.
    pub name: String,
    /// The version it is now.
    pub version: i64,
    /// It replaced one with the same name.
    pub updated: bool,
}

/// A fingerprint of the files themselves, for sources that give nothing better.
pub fn fingerprint(files: &[SkillFile]) -> String {
    let mut parts: Vec<String> = files
        .iter()
        .map(|f| format!("{}={}", f.path, f.hash))
        .collect();
    parts.sort();
    hash_of(parts.join("\n").as_bytes())
}

/// Check `files` and keep them as waiting. `hash` is the source's own
/// fingerprint when it has one (GitHub's blob ids); otherwise one is made from the files.
/// Nothing is kept when the check refuses them.
pub async fn stage(
    db: &Db,
    source: &str,
    source_ref: &str,
    hash: Option<String>,
    files: Vec<Incoming>,
) -> Result<i64> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    stage_at(db, now, source, source_ref, hash, files).await
}

/// [`stage`] at a given time: what waited too long is thrown away first.
async fn stage_at(
    db: &Db,
    now_ms: i64,
    source: &str,
    source_ref: &str,
    hash: Option<String>,
    files: Vec<Incoming>,
) -> Result<i64> {
    purge(db, now_ms).await?;
    let Packed { meta, files } = pack::pack(files)?;
    let source_hash = hash.unwrap_or_else(|| fingerprint(&files));
    Ok(db
        .pending_add(NewPending {
            source: source.to_owned(),
            source_ref: source_ref.to_owned(),
            source_hash,
            name: meta.name,
            description: meta.description,
            files,
        })
        .await?)
}

/// Whether `bot` knows every skill (not only the ticked ones).
async fn knows_all(db: &Db, bot: i64) -> bool {
    let ctx = ViewCtx {
        bot: Some(bot),
        device: None,
    };
    !db.get_setting("bot.skills.mode", ctx)
        .await
        .is_ok_and(|(v, _)| v.as_str() == Some("selected"))
}

pub(crate) async fn bots_that_would_know(
    db: &Db,
    existing: Option<&SkillRow>,
) -> Result<Vec<(i64, String)>> {
    let ticked = match existing {
        Some(s) => db.skill_ticks_of_skill(s.id).await?,
        None => Vec::new(),
    };
    let mut out = Vec::new();
    for bot in db.list_bots(false).await? {
        if knows_all(db, bot.id).await || ticked.contains(&bot.id) {
            out.push((bot.id, bot.name));
        }
    }
    Ok(out)
}

/// The card of a waiting skill, or `None` when there is no such one.
pub async fn card(db: &Db, id: i64) -> Result<Option<Card>> {
    let Some(pending) = db.pending_get(id).await? else {
        return Ok(None);
    };
    let files = db.pending_files(id).await?;
    let existing = db.skill_by_name(&pending.name).await?;
    let update = match &existing {
        Some(s) => Some(Update {
            skill_id: s.id,
            from: s.version,
            to: s.version + 1,
            changes: diff::changes(&db.skill_files(s.id, None).await?, &files),
        }),
        None => None,
    };
    let bots = bots_that_would_know(db, existing.as_ref()).await?;
    let files = files
        .iter()
        .map(|f| {
            (
                f.path.clone(),
                f.content.len(),
                f.path.starts_with("scripts/"),
            )
        })
        .collect();
    Ok(Some(Card {
        pending,
        files,
        update,
        bots,
    }))
}

/// One file of a waiting skill, to read before installing.
pub async fn file(db: &Db, id: i64, path: &str) -> Result<Option<SkillFile>> {
    Ok(db
        .pending_files(id)
        .await?
        .into_iter()
        .find(|f| f.path == path))
}

/// The user pressed 「install」: put the waiting skill in the library. A skill
/// with the same name gets a new version; its switch and its Bots stay.
pub async fn install(db: &Db, id: i64) -> Result<Option<Installed>> {
    let import_bots = db.pending_bots(id).await?;
    let Some((p, files)) = db.pending_take(id).await? else {
        return Ok(None);
    };
    let updated = db.skill_by_name(&p.name).await?.is_some();
    let saved_by = (p.source == "bot")
        .then(|| p.source_ref.parse::<i64>().ok())
        .flatten();
    let note = if updated { "update" } else { "install" };
    let (skill_id, version) = db
        .skill_save(NewSkill {
            id: None,
            name: p.name.clone(),
            description: p.description,
            source: p.source.clone(),
            builtin_key: None,
            note: note.to_owned(),
            files,
        })
        .await?;
    db.skill_set_origin(skill_id, &p.source, &p.source_ref, &p.source_hash)
        .await?;
    if let Some(bot) = saved_by {
        // a skill the Bot saved is one it knows (FR-skill-20)
        let mut ticked = db.skill_ticks_of_bot(bot).await?;
        if !ticked.contains(&skill_id) {
            ticked.push(skill_id);
            db.skill_set_ticks(bot, ticked).await?;
        }
    }
    db.skill_tick_for_bots(&import_bots, skill_id).await?; // ticked in the old version (wiki 22)
    Ok(Some(Installed {
        skill_id,
        name: p.name,
        version,
        updated,
    }))
}

/// The user changed `SKILL.md` on the card before installing: the waiting skill
/// is made again with the new text (checked like any other) and the old one
/// goes. Returns the new id, `None` when there is no such waiting skill.
pub async fn replace_md(db: &Db, id: i64, text: &str) -> Result<Option<i64>> {
    let Some(p) = db.pending_get(id).await? else {
        return Ok(None);
    };
    let mut files: Vec<Incoming> = db
        .pending_files(id)
        .await?
        .into_iter()
        .filter(|f| f.path != "SKILL.md")
        .map(|f| Incoming::new(f.path, f.content))
        .collect();
    files.push(Incoming::new("SKILL.md", text));
    let new = stage(db, &p.source, &p.source_ref, None, files).await?;
    db.pending_remove(id).await?;
    Ok(Some(new))
}

/// The user said no.
pub async fn cancel(db: &Db, id: i64) -> Result<bool> {
    Ok(db.pending_remove(id).await?)
}

/// Throw away what waited too long.
pub async fn purge(db: &Db, now_ms: i64) -> Result<usize> {
    Ok(db.pending_purge(now_ms - KEEP_PENDING_MS).await?)
}

#[cfg(test)]
mod tests {
    use anybot_store::NewSkill;

    use super::*;

    fn md(name: &str, body: &str) -> String {
        format!("---\nname: {name}\ndescription: about {name}\n---\n{body}")
    }

    fn files(name: &str, body: &str) -> Vec<Incoming> {
        vec![
            Incoming::new("SKILL.md", md(name, body)),
            Incoming::new("scripts/run.py", "print(1)"),
        ]
    }

    fn db(name: &str) -> Db {
        anybot_tools::test_support::temp_db(name)
    }

    // FR-skill-6, NFR-skill-5
    #[tokio::test]
    async fn nothing_is_in_the_library_until_it_is_installed() {
        let db = db("pending-install");
        let id = stage(&db, "upload", "", None, files("xlsx", "one"))
            .await
            .unwrap();
        assert!(db.skills_list(false).await.unwrap().is_empty());
        let card = card(&db, id).await.unwrap().unwrap();
        assert_eq!(card.pending.name, "xlsx");
        assert_eq!(card.files.len(), 2);
        assert!(card.files.iter().any(|f| f.0 == "scripts/run.py" && f.2));
        assert!(card.update.is_none());
        let done = install(&db, id).await.unwrap().unwrap();
        assert_eq!((done.version, done.updated), (1, false));
        assert_eq!(db.skills_list(false).await.unwrap().len(), 1);
        assert!(
            install(&db, id).await.unwrap().is_none(),
            "a second click finds nothing"
        );
    }

    // FR-skill-6, FR-skill-4
    #[tokio::test]
    async fn the_same_name_says_which_versions_and_what_differs() {
        let db = db("pending-update");
        let (sid, _) = db
            .skill_save(NewSkill {
                id: None,
                name: "xlsx".into(),
                description: "d".into(),
                source: "manual".into(),
                builtin_key: None,
                note: String::new(),
                files: pack::pack(files("xlsx", "one")).unwrap().files,
            })
            .await
            .unwrap();
        db.skill_set_enabled(sid, false).await.unwrap();
        let id = stage(&db, "upload", "", None, files("XLSX", "two"))
            .await
            .unwrap();
        let c = card(&db, id).await.unwrap().unwrap();
        let u = c.update.as_ref().unwrap();
        assert_eq!((u.skill_id, u.from, u.to), (sid, 1, 2));
        assert_eq!(u.changes.len(), 1);
        assert_eq!(u.changes[0].path, "SKILL.md");
        assert!(u.changes[0].lines.contains(&"+ two".to_owned()));
        let done = install(&db, id).await.unwrap().unwrap();
        assert_eq!((done.skill_id, done.version, done.updated), (sid, 2, true));
        assert!(
            !db.skill_get(sid).await.unwrap().unwrap().enabled,
            "the switch stays"
        );
    }

    // NFR-skill-4
    #[tokio::test]
    async fn a_refused_pack_leaves_nothing_waiting() {
        let db = db("pending-refused");
        let mut bad = files("xlsx", "one");
        bad.push(Incoming::new("../x", "x"));
        assert!(stage(&db, "upload", "", None, bad).await.is_err());
        assert!(db.pending_get(1).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn cancel_and_purge_throw_a_waiting_skill_away() {
        let db = db("pending-cancel");
        let a = stage(&db, "upload", "", None, files("a", "x"))
            .await
            .unwrap();
        let b = stage(&db, "upload", "", None, files("b", "x"))
            .await
            .unwrap();
        assert!(cancel(&db, a).await.unwrap());
        assert!(!cancel(&db, a).await.unwrap());
        assert_eq!(purge(&db, i64::MAX / 2).await.unwrap(), 1);
        assert!(card(&db, b).await.unwrap().is_none());
        assert!(file(&db, b, "SKILL.md").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn bringing_in_a_new_skill_throws_away_what_waited_over_a_day() {
        let db = db("pending-auto-purge");
        let old = stage(&db, "upload", "", None, files("a", "x"))
            .await
            .unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
        let soon = stage_at(
            &db,
            now + KEEP_PENDING_MS / 2,
            "upload",
            "",
            None,
            files("b", "x"),
        )
        .await
        .unwrap();
        assert!(
            card(&db, old).await.unwrap().is_some(),
            "half a day is not too long"
        );
        let late = stage_at(
            &db,
            now + KEEP_PENDING_MS * 2,
            "upload",
            "",
            None,
            files("c", "x"),
        )
        .await
        .unwrap();
        // row ids are reused once the table is empty, so look at the names
        let names = |id| {
            let db = db.clone();
            async move { card(&db, id).await.unwrap().map(|c| c.pending.name) }
        };
        assert_eq!(names(late).await.as_deref(), Some("c"));
        assert_ne!(names(old).await.as_deref(), Some("a"));
        assert_ne!(names(soon).await.as_deref(), Some("b"));
    }

    #[tokio::test]
    async fn a_file_can_be_read_before_installing() {
        let db = db("pending-file");
        let id = stage(&db, "upload", "", None, files("a", "x"))
            .await
            .unwrap();
        let f = file(&db, id, "scripts/run.py").await.unwrap().unwrap();
        assert_eq!(f.content, b"print(1)");
    }

    #[tokio::test]
    async fn the_card_lists_the_bots_that_would_know_it() {
        let db = db("pending-bots");
        let all = db
            .create_bot(anybot_store::NewBot {
                name: "甲".into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name("甲"),
                pinned: true,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap();
        let id = stage(&db, "upload", "", None, files("a", "x"))
            .await
            .unwrap();
        let c = card(&db, id).await.unwrap().unwrap();
        assert_eq!(c.bots, vec![(all.id, "甲".to_owned())]);
        assert_eq!(c.to_json()["bots"][0]["name"], "甲");
    }

    // FR-skill-18, FR-skill-20
    #[tokio::test]
    async fn editing_the_card_makes_the_card_again_and_a_bot_save_ticks_the_bot() {
        let db = db("pending-replace");
        let bot = db
            .create_bot(anybot_store::NewBot {
                name: "甲".into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name("甲"),
                pinned: true,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap();
        let id = stage(&db, "bot", &bot.id.to_string(), None, files("a", "one"))
            .await
            .unwrap();
        let new = replace_md(&db, id, &md("a", "two")).await.unwrap().unwrap();
        assert!(
            card(&db, id).await.unwrap().is_none(),
            "the old card is gone"
        );
        assert!(replace_md(&db, id, "x").await.unwrap().is_none());
        assert!(replace_md(&db, new, "no front matter").await.is_err());
        let done = install(&db, new).await.unwrap().unwrap();
        let body = db
            .skill_file(done.skill_id, "SKILL.md")
            .await
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&body.content).contains("two"));
        assert_eq!(
            db.skill_ticks_of_bot(bot.id).await.unwrap(),
            vec![done.skill_id]
        );
    }
}
