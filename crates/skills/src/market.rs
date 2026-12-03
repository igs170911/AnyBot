//! The market (FR-skill-8): the list kept in the database (the built-in skills
//! and a few open-source ones), which of them are already in the library, and
//! which have a newer version at their source. Adding or updating one goes
//! through the confirm card like everything else.

use anybot_store::{Db, MarketRow, SkillOrigin, SkillRow};

use crate::builtin;
use crate::error::{Error, Result};
use crate::github::{self, Source};
use crate::pack::Incoming;
use crate::pending;
use crate::remote::Remote;

/// Where an entry stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not in the library.
    New,
    /// In the library (「added」).
    Added,
    /// In the library, and the source has a newer version.
    Update,
}

impl State {
    /// The word the API uses.
    pub fn word(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Added => "added",
            Self::Update => "update",
        }
    }
}

/// One line of the market with its state.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The line.
    pub row: MarketRow,
    /// Where it stands.
    pub state: State,
    /// The skill in the library, when it is there.
    pub skill_id: Option<i64>,
}

/// What a built-in skill's files look like in this build.
fn builtin_hash(key: &str) -> Option<String> {
    let files = builtin::files_of(key);
    if files.is_empty() {
        return None;
    }
    let packed = crate::pack::pack(files).ok()?;
    Some(pending::fingerprint(&packed.files))
}

/// The installed skill a line stands for, and whether it was installed from that very source.
fn find<'a>(
    row: &MarketRow,
    origins: &'a [SkillOrigin],
    skills: &[SkillRow],
) -> Option<(&'a SkillOrigin, bool)> {
    let marker = format!("builtin:{}", row.reference);
    let exact = origins.iter().find(|o| {
        o.source_ref == marker
            || (row.kind == "builtin" && o.builtin_key.as_deref() == Some(row.reference.as_str()))
            || (row.kind == "github" && o.source_ref == row.reference)
    });
    if let Some(o) = exact {
        return Some((o, true));
    }
    // the same name from somewhere else still counts as added
    origins
        .iter()
        .find(|o| {
            skills
                .iter()
                .any(|s| s.id == o.skill_id && s.name.eq_ignore_ascii_case(&row.name))
        })
        .map(|o| (o, false))
}

/// The market with the state of each line.
pub async fn list(db: &Db) -> Result<Vec<Entry>> {
    let origins = db.skill_origins().await?;
    let skills = db.skills_list(false).await?;
    let mut out = Vec::new();
    for row in db.market_list().await? {
        let found = find(&row, &origins, &skills);
        let latest = if row.kind == "builtin" {
            builtin_hash(&row.reference).unwrap_or_default()
        } else {
            row.latest_hash.clone()
        };
        let state = match found {
            None => State::New,
            Some((o, true))
                if !o.source_hash.is_empty() && !latest.is_empty() && o.source_hash != latest =>
            {
                State::Update
            }
            Some(_) => State::Added,
        };
        out.push(Entry {
            skill_id: found.map(|(o, _)| o.skill_id),
            row,
            state,
        });
    }
    Ok(out)
}

/// Look at every source on the list again and remember what it looks like, so
/// 「update available」 is true. A source that cannot be reached is left as it was;
/// stops at once when GitHub says to wait. Returns how many were checked.
pub async fn refresh(db: &Db, remote: &Remote) -> Result<usize> {
    let mut checked = 0;
    for row in db.market_list().await? {
        if row.kind != "github" {
            continue;
        }
        let source = github::parse(&row.reference, &remote.raw)?;
        match github::dir_hash(remote, &source).await {
            Ok(hash) => {
                db.market_set_latest(&row.key, &hash).await?;
                checked += 1;
            }
            Err(e) if anybot_core::flat(&e.to_string()).starts_with("skill_github_limited") => {
                return Err(e);
            }
            Err(_) => {}
        }
    }
    Ok(checked)
}

/// Bring a market skill in as a waiting skill (nothing is installed until the card is confirmed).
pub async fn stage(db: &Db, remote: &Remote, key: &str) -> Result<Option<i64>> {
    let Some(row) = db.market_list().await?.into_iter().find(|r| r.key == key) else {
        return Ok(None);
    };
    if row.kind == "builtin" {
        let files: Vec<Incoming> = builtin::files_of(&row.reference);
        if files.is_empty() {
            return Err(Error::bad("skill_source_unknown", &[]));
        }
        let marker = format!("builtin:{}", row.reference);
        return Ok(Some(
            pending::stage(db, "builtin", &marker, None, files).await?,
        ));
    }
    let source: Source = github::parse(&row.reference, &remote.raw)?;
    let fetched = github::fetch(remote, &source).await?;
    let id = pending::stage(
        db,
        "market",
        &row.reference,
        Some(fetched.hash),
        fetched.files,
    )
    .await?;
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeGithub;

    const MD: &str = "---\nname: algorithmic-art\ndescription: d\n---\nbody";

    fn state_of(list: &[Entry], key: &str) -> State {
        list.iter().find(|e| e.row.key == key).unwrap().state
    }

    async fn db_with_fake_entry(name: &str) -> (Db, FakeGithub) {
        let db = anybot_tools::test_support::temp_db(name);
        let fake = FakeGithub::with_skill("art", &[("SKILL.md", MD)])
            .await
            .unwrap();
        let row = MarketRow {
            key: "o-art".into(),
            name: "algorithmic-art".into(),
            description: "d".into(),
            kind: "github".into(),
            reference: "o/r/skills/art".into(),
            latest_hash: String::new(),
            checked_ms: None,
        };
        db.market_put(row, 99).await.unwrap();
        (db, fake)
    }

    // FR-skill-8
    #[tokio::test]
    async fn a_market_skill_is_new_then_added_after_it_is_installed() {
        let (db, fake) = db_with_fake_entry("market-added").await;
        let remote = Remote::fake(&fake.base);
        crate::seed(&db).await.unwrap();
        let list = list(&db).await.unwrap();
        assert_eq!(
            state_of(&list, "xlsx"),
            State::Added,
            "the built-in ones are in the library"
        );
        assert_eq!(state_of(&list, "o-art"), State::New);
        let id = stage(&db, &remote, "o-art").await.unwrap().unwrap();
        assert_eq!(
            state_of(&super::list(&db).await.unwrap(), "o-art"),
            State::New,
            "waiting is not added"
        );
        pending::install(&db, id).await.unwrap().unwrap();
        assert_eq!(
            state_of(&super::list(&db).await.unwrap(), "o-art"),
            State::Added
        );
        assert!(stage(&db, &remote, "nope").await.unwrap().is_none());
    }

    // FR-skill-8
    #[tokio::test]
    async fn a_newer_source_shows_as_an_update_after_a_refresh() {
        let (db, fake) = db_with_fake_entry("market-update").await;
        let remote = Remote::fake(&fake.base);
        let id = stage(&db, &remote, "o-art").await.unwrap().unwrap();
        pending::install(&db, id).await.unwrap();
        assert_eq!(refresh(&db, &remote).await.unwrap(), 1);
        assert_eq!(state_of(&list(&db).await.unwrap(), "o-art"), State::Added);
        fake.put("skills/art/SKILL.md", &format!("{MD}\nmore"));
        refresh(&db, &remote).await.unwrap();
        assert_eq!(state_of(&list(&db).await.unwrap(), "o-art"), State::Update);
        // updating goes through the card again, and then it is up to date
        let id = stage(&db, &remote, "o-art").await.unwrap().unwrap();
        let card = pending::card(&db, id).await.unwrap().unwrap();
        assert_eq!(card.update.as_ref().map(|u| (u.from, u.to)), Some((1, 2)));
        pending::install(&db, id).await.unwrap();
        assert_eq!(state_of(&list(&db).await.unwrap(), "o-art"), State::Added);
    }

    // FR-skill-7
    #[tokio::test]
    async fn a_deleted_built_in_skill_can_be_added_back_from_the_market() {
        let db = anybot_tools::test_support::temp_db("market-builtin");
        crate::seed(&db).await.unwrap();
        let xlsx = db.skill_by_name("xlsx").await.unwrap().unwrap();
        db.skill_delete(xlsx.id).await.unwrap();
        assert_eq!(state_of(&list(&db).await.unwrap(), "xlsx"), State::New);
        let id = stage(&db, &Remote::default(), "xlsx")
            .await
            .unwrap()
            .unwrap();
        pending::install(&db, id).await.unwrap().unwrap();
        assert_eq!(state_of(&list(&db).await.unwrap(), "xlsx"), State::Added);
    }

    // FR-skill-8
    #[tokio::test]
    async fn an_optional_built_in_skill_is_added_through_the_card() {
        let db = anybot_tools::test_support::temp_db("market-optional");
        crate::seed(&db).await.unwrap();
        assert_eq!(
            state_of(&list(&db).await.unwrap(), "daily-checkin"),
            State::New
        );
        let id = stage(&db, &Remote::default(), "daily-checkin")
            .await
            .unwrap()
            .unwrap();
        assert!(db.skill_by_name("每日打卡").await.unwrap().is_none());
        pending::install(&db, id).await.unwrap().unwrap();
        assert_eq!(
            state_of(&list(&db).await.unwrap(), "daily-checkin"),
            State::Added
        );
    }

    #[tokio::test]
    async fn a_rate_limit_stops_the_refresh() {
        let (db, fake) = db_with_fake_entry("market-limited").await;
        *fake.limited.lock().unwrap() = true;
        let e = refresh(&db, &Remote::fake(&fake.base)).await.unwrap_err();
        assert_eq!(anybot_core::flat(&e.to_string()), "skill_github_limited");
    }
}
