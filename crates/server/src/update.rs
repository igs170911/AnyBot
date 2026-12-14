//! Updating this host (FR-set-26): asking the update source for the latest
//! release (every day on the job timer, or when the person asks), putting a
//! checked release in place after a backup, and telling how it went once the
//! program has started again. A start that fails goes back to the program
//! before ([`back_out`], called by the app).

mod hands;
#[cfg(test)]
mod hands_tests;
pub(crate) mod native;
#[cfg(test)]
mod tests;

pub(crate) use hands::{HandSource, HandUpdate};

use std::path::{Path, PathBuf};

use anybot_flows::{BoxFuture, OtherJob, Rule};
use anybot_store::{Db, NewEvent, ViewCtx};
use anybot_update::{CURRENT, Error, Pending, Release, Signed};
use serde_json::{Value, json};

/// The job table's kind of the daily check.
pub(crate) const JOB_KIND: &str = "update_check";
/// When the daily check runs (after the daily backup's default 04:00).
const CHECK_TIME: &str = "04:30";

/// `<data folder>/updates`.
pub(crate) fn updates_dir(db: &Db) -> PathBuf {
    db.data_dir().join(anybot_update::DIR)
}

async fn setting(db: &Db, key: &str) -> Value {
    db.get_setting(key, ViewCtx::default())
        .await
        .map(|(v, _)| v)
        .unwrap_or(Value::Null)
}

/// The update source; empty when none is set.
pub(crate) async fn source(db: &Db) -> String {
    setting(db, "update.source")
        .await
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

async fn append(db: &Db, kind: &str, body: &Value) {
    if let Err(e) = db
        .append(NewEvent::new(kind, "system", body.to_string()))
        .await
    {
        eprintln!("writing {kind} failed: {e}");
    }
}

/// Ask the update source for the latest release and write down what it said
/// (`update.checked`). With no source nothing connects and nothing is written.
pub(crate) async fn check(db: &Db, auto: bool) -> Result<(Signed, Release), Error> {
    let src = source(db).await;
    let got = anybot_update::fetch_release(&src, &anybot_update::trusted()).await;
    let body = match &got {
        Ok((_, r)) => json!({
            "latest": r.version, "date": r.date, "notes": r.notes, "auto": auto,
        }),
        Err(Error::NoSource) => return got,
        Err(e) => json!({ "error": e.code(), "detail": e.detail(), "auto": auto }),
    };
    append(db, "update.checked", &body).await;
    got
}

fn event_json(e: Option<anybot_store::Event>) -> Value {
    e.map_or(Value::Null, |e| {
        let mut body: Value = serde_json::from_str(&e.data.body).unwrap_or(json!({}));
        body["at_ms"] = json!(e.at_ms);
        body["kind"] = json!(e.data.kind);
        body
    })
}

/// What the update card shows: this version, the last check, whether a newer
/// one is there, and how the last update went.
pub(crate) async fn status(db: &Db) -> Value {
    let checked = event_json(db.last_event_of(&["update.checked"]).await.ok().flatten());
    let last = event_json(
        db.last_event_of(&["update.done", "update.failed"])
            .await
            .ok()
            .flatten(),
    );
    let available = checked["latest"]
        .as_str()
        .is_some_and(|v| anybot_update::newer(v, CURRENT));
    json!({
        "current": CURRENT,
        "package": native::current(),
        "source_set": !source(db).await.is_empty(),
        "auto_check": setting(db, "update.auto_check").await.as_bool().unwrap_or(true),
        "checked": checked,
        "available": available,
        "last": last,
    })
}

/// Keep the release list beside the files of its version: the hands get the
/// list with their file and check it with their own copy of the key.
fn keep_list(dir: &Path, signed: &Signed) -> Result<(), Error> {
    let write = |name: &str, text: &str| {
        std::fs::write(dir.join(name), text).map_err(|e| Error::Replace(e.to_string()))
    };
    write("latest.json", &signed.text)?;
    write("latest.json.sig", &signed.sig)
}

/// The release list kept for `version` (see [`keep_list`]), checked again.
pub(crate) fn kept_list(db: &Db, version: &str) -> Option<(Signed, Release)> {
    let dir = updates_dir(db).join(version);
    let signed = Signed {
        text: std::fs::read_to_string(dir.join("latest.json")).ok()?,
        sig: std::fs::read_to_string(dir.join("latest.json.sig")).ok()?,
    };
    let release = signed.open(&anybot_update::trusted()).ok()?;
    Some((signed, release))
}

/// Get the program of `release` for `os`/`arch` into `updates/<version>/`, checked.
pub(crate) async fn program_for(
    db: &Db,
    (signed, release): (&Signed, &Release),
    (os, arch): (&str, &str),
) -> Result<PathBuf, Error> {
    let dir = updates_dir(db).join(&release.version);
    let file = anybot_update::fetch_file(release.file_for(os, arch)?, &dir).await?;
    keep_list(&dir, signed)?;
    Ok(file)
}

/// What stopped an install before anything changed.
#[derive(Debug)]
pub(crate) enum Refused {
    /// Another update is being put in place.
    Busy,
    /// There is no newer version.
    None,
    /// The backup before the update could not be made.
    Backup(anybot_store::Error),
    /// Getting or checking the release failed.
    Update(Error),
}

impl From<Error> for Refused {
    fn from(e: Error) -> Self {
        Self::Update(e)
    }
}

/// Put the latest release in place of `exe`: checked, run once, a backup
/// first, the program before kept; the caller then restarts. The version put in place.
pub(crate) async fn install(
    db: &Db,
    run: &crate::runtime::Run,
) -> Result<(String, Option<PathBuf>), Refused> {
    let Some(_one) = run.try_updating() else {
        return Err(Refused::Busy);
    };
    let exe = run
        .exe()
        .ok_or_else(|| Error::Replace("the program's path is unknown".into()))?;
    let (signed, release) = check(db, false).await?;
    if !anybot_update::newer(&release.version, CURRENT) {
        return Err(Refused::None);
    }
    if let Some(kind) = native::kind(&exe) {
        let package = native::download(&updates_dir(db), &release, kind).await?;
        crate::backup::back_up(db, false)
            .await
            .map_err(Refused::Backup)?;
        native::open(&package)?;
        return Ok((release.version, Some(package)));
    }
    let file = program_for(db, (&signed, &release), anybot_update::platform()).await?;
    anybot_update::check_runs(&file, &release.version).await?;
    let made = crate::backup::back_up(db, false)
        .await
        .map_err(Refused::Backup)?;
    let updates = updates_dir(db);
    let (from, to) = (exe.clone(), file.clone());
    let u = updates.clone();
    tokio::task::spawn_blocking(move || anybot_update::replace_exe(&from, &to, &u))
        .await
        .map_err(|e| Error::Replace(e.to_string()))??;
    let pending = Pending {
        from: CURRENT.to_owned(),
        to: release.version.clone(),
        backup: Some(made.info.path.display().to_string()),
    };
    anybot_update::write_pending(&updates, &pending).map_err(|e| Error::Replace(e.to_string()))?;
    Ok((release.version, None))
}

/// After the server started: write down how the last update went.
pub(crate) async fn after_start(db: &Db) {
    let updates = updates_dir(db);
    if let Some(f) = anybot_update::take_failed(&updates) {
        let body = json!({ "from": f.from, "to": f.to, "why": f.why });
        append(db, "update.failed", &body).await;
    }
    // still pending once the server is up: the new program started
    if let Some(p) = anybot_update::read_pending(&updates) {
        append(db, "update.done", &json!({ "from": p.from, "to": p.to })).await;
        anybot_update::clear_pending(&updates);
    }
}

/// The new program could not start (`why`): put the program before back at
/// `exe`, get the backup made before the update ready to go back in, and
/// leave the failed mark for it. True when the caller should start `exe` again.
pub fn back_out(dir: &Path, exe: &Path, why: &str) -> bool {
    let updates = dir.join(anybot_update::DIR);
    let Some(p) = anybot_update::read_pending(&updates) else {
        return false;
    };
    anybot_update::clear_pending(&updates);
    if p.to != CURRENT {
        return false;
    }
    if let Err(e) = anybot_update::put_back(exe, &updates) {
        eprintln!("putting the program before back failed: {e}");
        return false;
    }
    if let Some(b) = &p.backup
        && let Err(e) = anybot_store::stage_restore(dir, Path::new(b), None)
    {
        eprintln!("getting the backup before the update ready failed: {e}");
    }
    let failed = anybot_update::Failed {
        from: p.from,
        to: p.to,
        why: why.to_owned(),
    };
    if let Err(e) = anybot_update::write_failed(&updates, &failed) {
        eprintln!("writing the failed mark failed: {e}");
    }
    true
}

/// The daily check as a job of the background job table.
pub(crate) struct DailyCheck {
    pub db: Db,
}

impl OtherJob for DailyCheck {
    fn rule(&self) -> BoxFuture<'_, Option<Rule>> {
        Box::pin(async move {
            let on = setting(&self.db, "update.auto_check")
                .await
                .as_bool()
                .unwrap_or(true);
            if !on || source(&self.db).await.is_empty() {
                return None;
            }
            serde_json::from_value(json!({ "freq": "days", "every": 1, "time": CHECK_TIME })).ok()
        })
    }

    fn run(&self) -> BoxFuture<'static, ()> {
        let db = self.db.clone();
        Box::pin(async move {
            match check(&db, true).await {
                Err(e) => eprintln!("the daily update check failed: {e}"),
                Ok((_, release)) if anybot_update::newer(&release.version, CURRENT) => {
                    if let Some(kind) = native::current()
                        && let Err(e) = native::download(&updates_dir(&db), &release, kind).await
                    {
                        eprintln!("package download failed: {e}");
                    }
                }
                Ok(_) => {}
            }
        })
    }
}
