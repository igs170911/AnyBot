//! The backup of everything (FR-set-22, 23): where it goes, what it is
//! called, keeping 7 days and 4 weeks, falling back to the data folder when
//! the chosen folder cannot be written, and the daily run on the timer of the
//! background job table. Every run is written down as an event.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use anybot_flows::{BoxFuture, OtherJob, Rule};
use anybot_store::{BackupInfo, Db, Made, NewEvent, ViewCtx};
use chrono::{Datelike, Local, TimeZone};
use serde_json::{Value, json};

/// The job table's kind of the daily backup.
pub(crate) const JOB_KIND: &str = "backup";

/// The data folder's own place for backups.
pub(crate) fn default_dir(db: &Db) -> PathBuf {
    db.data_dir().join("backups")
}

async fn text_setting(db: &Db, key: &str) -> String {
    db.get_setting(key, ViewCtx::default())
        .await
        .ok()
        .and_then(|(v, _)| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The folder chosen in the settings, or the data folder's own.
pub(crate) async fn chosen_dir(db: &Db) -> PathBuf {
    let dir = text_setting(db, "backup.dir").await;
    if dir.is_empty() {
        default_dir(db)
    } else {
        PathBuf::from(dir)
    }
}

/// The day of `ms` on this computer's calendar, counted from 1970-01-01.
pub(crate) fn local_day(ms: i64) -> i64 {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map_or(ms.div_euclid(86_400_000), |t| {
            i64::from(t.date_naive().num_days_from_ce()) - 719_163
        })
}

/// A backup's file name: when it was made, on this computer's clock, to the
/// millisecond (a backup made just before a restore never takes the name of
/// the one being restored).
pub(crate) fn file_name(ms: i64) -> String {
    let t = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now);
    format!("anybot-{}.db", t.format("%Y-%m-%d-%H%M%S%3f"))
}

fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

fn done_event(made: &Made, auto: bool, failed: Option<(&Path, &str)>) -> NewEvent {
    let dir = made
        .info
        .path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let mut body = json!({
        "name": made.info.name, "bytes": made.info.bytes, "files": made.files,
        "ms": i64::try_from(made.took.as_millis()).unwrap_or(i64::MAX),
        "auto": auto, "dir": dir,
    });
    if let Some((d, why)) = failed {
        body["failed_dir"] = json!(d.display().to_string());
        body["why"] = json!(why);
    }
    NewEvent::new("backup.done", "system", body.to_string())
}

fn prune(dir: &Path) {
    let removed = anybot_store::prune_backups(dir, &local_day);
    if removed > 0 {
        eprintln!("removed {removed} old backup(s) from {}", dir.display());
    }
}

/// Make a backup now in the chosen folder; when it cannot be written there,
/// in the data folder's own instead (the card says so). The run is logged.
pub(crate) async fn back_up(db: &Db, auto: bool) -> Result<Made, anybot_store::Error> {
    let wanted = chosen_dir(db).await;
    let name = file_name(now_ms());
    let first = db.backup_into(&wanted, &name).await;
    let fallback = default_dir(db);
    let (made, failed) = match first {
        Ok(made) => (made, None),
        Err(e) if wanted != fallback => {
            let why = e.to_string();
            match db.backup_into(&fallback, &name).await {
                Ok(made) => (made, Some(why)),
                Err(e2) => return Err(failed(db, &wanted, &e2, auto).await),
            }
        }
        Err(e) => return Err(failed(db, &wanted, &e, auto).await),
    };
    let dir = made.info.path.parent().map(Path::to_path_buf);
    if let Some(d) = dir {
        let _ = tokio::task::spawn_blocking(move || prune(&d)).await;
    }
    let ev = done_event(
        &made,
        auto,
        failed.as_deref().map(|w| (wanted.as_path(), w)),
    );
    db.append(ev).await?;
    Ok(made)
}

async fn failed(db: &Db, dir: &Path, e: &anybot_store::Error, auto: bool) -> anybot_store::Error {
    let body = json!({ "dir": dir.display().to_string(), "why": e.to_string(), "auto": auto });
    if let Err(log) = db
        .append(NewEvent::new("backup.failed", "system", body.to_string()))
        .await
    {
        eprintln!("logging a failed backup failed: {log}");
    }
    eprintln!("backup failed in {}: {e}", dir.display());
    anybot_store::Error::BadBackup("backup_failed")
}

/// The backups that can be restored, newest first, without the same file
/// twice: the chosen folder's and the data folder's own.
pub(crate) async fn all_backups(db: &Db) -> Vec<(BackupInfo, bool)> {
    let dirs = [chosen_dir(db).await, default_dir(db)];
    tokio::task::spawn_blocking(move || {
        let mut all: Vec<BackupInfo> = Vec::new();
        for d in dirs.iter() {
            for b in anybot_store::list_backups(d) {
                if !all.iter().any(|x| x.path == b.path) {
                    all.push(b);
                }
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.at_ms));
        let kept = anybot_store::kept(&all, &local_day);
        all.into_iter()
            .map(|b| {
                let weekly = kept.iter().any(|(k, w)| *w && k.path == b.path);
                (b, weekly)
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// How the last backup went, for the card: the event's body and when.
pub(crate) async fn last_run(db: &Db) -> Value {
    match db.last_backup_event().await {
        Ok(Some(e)) => {
            let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
            json!({ "ok": e.data.kind == "backup.done", "at_ms": e.at_ms, "detail": body })
        }
        _ => Value::Null,
    }
}

/// The daily backup as a job of the background job table.
pub(crate) struct Daily {
    pub db: Db,
}

impl OtherJob for Daily {
    fn rule(&self) -> BoxFuture<'_, Option<Rule>> {
        Box::pin(async move {
            let on = self
                .db
                .get_setting("backup.auto", ViewCtx::default())
                .await
                .ok()
                .and_then(|(v, _)| v.as_bool())
                .unwrap_or(true);
            if !on {
                return None;
            }
            let time = text_setting(&self.db, "backup.time").await;
            serde_json::from_value(json!({ "freq": "days", "every": 1, "time": time })).ok()
        })
    }

    fn run(&self) -> BoxFuture<'static, ()> {
        let db = self.db.clone();
        Box::pin(async move {
            if let Err(e) = back_up(&db, true).await {
                eprintln!("the daily backup failed: {e}");
            }
        })
    }
}
