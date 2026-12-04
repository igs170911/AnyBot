//! Tests of the migration runner on its own: refusals, rollbacks, backups and the list itself.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::{MIGRATIONS, Migration, apply, backup_to, migrate, restore, user_version};
use crate::error::Error;
use crate::test_support::temp_dir;

const A: Migration = Migration {
    name: "a",
    sql: "CREATE TABLE a (x INTEGER); INSERT INTO a VALUES (1);",
};
const B: Migration = Migration {
    name: "b",
    sql: "INSERT INTO a VALUES (2);",
};
const DANGLING: Migration = Migration {
    name: "dangling",
    sql: "CREATE TABLE p (id INTEGER PRIMARY KEY);
          CREATE TABLE c (pid INTEGER REFERENCES p (id));
          INSERT INTO c VALUES (5);",
};
const REBUILD: Migration = Migration {
    name: "rebuild",
    sql: "CREATE TABLE p (id INTEGER PRIMARY KEY);
          CREATE TABLE c (pid INTEGER REFERENCES p (id));
          INSERT INTO p VALUES (1); INSERT INTO c VALUES (1);
          DROP TABLE p;
          CREATE TABLE p (id INTEGER PRIMARY KEY); INSERT INTO p VALUES (1);",
};

fn paths(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    let db = dir.join("anybot.db");
    (dir, db)
}

fn count(db: &Path, table: &str) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

// The list is in the order migrations reached main, not by number: a branch
// merged later appends after what main already shipped, so a database at
// version N keeps meaning the same first N steps.
#[test]
fn the_shipped_list_has_unique_numbers_and_every_step_has_sql() {
    let mut seen = std::collections::HashSet::new();
    for m in MIGRATIONS {
        assert!(!m.sql.trim().is_empty(), "{} is empty", m.name);
        assert!(seen.insert(&m.name[..4]), "{} reuses its number", m.name);
    }
}

// What main shipped before each later merge stays a prefix of the list.
#[test]
fn shipped_steps_keep_their_place() {
    let names: Vec<&str> = MIGRATIONS.iter().map(|m| m.name).collect();
    let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
    assert_eq!(
        at("0046_use_machine_harmless") + 1,
        at("0050_ask_bot_allowed")
    );
    assert_eq!(at("0050_ask_bot_allowed") + 1, at("0047_rules"));
}

#[test]
fn a_database_from_a_newer_program_is_refused_untouched() {
    let (dir, db) = paths("migrate-too-new");
    assert_eq!(migrate(&dir, &db, &[A, B]).unwrap(), 2);
    let err = migrate(&dir, &db, &[A]).unwrap_err();
    assert!(matches!(err, Error::TooNew { found: 2, known: 1 }), "{err}");
    assert_eq!(count(&db, "a"), 2);
    assert!(!dir.join("backups").exists());
}

#[test]
fn an_up_to_date_database_is_left_alone_without_a_backup() {
    let (dir, db) = paths("migrate-current");
    migrate(&dir, &db, &[A]).unwrap();
    assert_eq!(migrate(&dir, &db, &[A]).unwrap(), 1);
    assert!(!dir.join("backups").exists());
}

#[test]
fn only_the_missing_steps_run_on_an_upgrade() {
    let (dir, db) = paths("migrate-skip");
    migrate(&dir, &db, &[A]).unwrap();
    assert_eq!(migrate(&dir, &db, &[A, B]).unwrap(), 2);
    // A would fail if it ran again (the table exists); B added exactly one row.
    assert_eq!(count(&db, "a"), 2);
    let conn = Connection::open(&db).unwrap();
    assert_eq!(user_version(&conn).unwrap(), 2);
}

// NFR-sys-12
#[test]
fn a_step_that_leaves_a_dangling_reference_is_rolled_back() {
    let (dir, db) = paths("migrate-dangling");
    let err = migrate(&dir, &db, &[DANGLING]).unwrap_err();
    let Error::Migration { name, source } = err else {
        panic!("wrong error");
    };
    assert_eq!(name, "dangling");
    assert!(
        source.to_string().contains("foreign key broken in c"),
        "{source}"
    );
    let conn = Connection::open(&db).unwrap();
    assert_eq!(user_version(&conn).unwrap(), 0);
    let tables: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('p', 'c')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0, "the whole step is undone");
}

#[test]
fn a_step_may_rebuild_a_parent_table_and_foreign_keys_come_back_on() {
    let conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    apply(&conn, &REBUILD, 1).unwrap();
    assert_eq!(user_version(&conn).unwrap(), 1);
    let on: bool = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert!(on);
    let failed = apply(&conn, &DANGLING, 2);
    assert!(failed.is_err());
    let on: bool = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert!(on, "also after a failure");
    assert_eq!(user_version(&conn).unwrap(), 1);
}

// NFR-sys-12
#[test]
fn a_backup_that_cannot_be_made_stops_the_upgrade_before_any_change() {
    let (dir, db) = paths("migrate-nobackup");
    migrate(&dir, &db, &[A]).unwrap();
    // `backups` is a file, so the folder cannot be made.
    std::fs::write(dir.join("backups"), b"in the way").unwrap();
    let err = migrate(&dir, &db, &[A, B]).unwrap_err();
    assert!(matches!(err, Error::Io { .. }), "{err}");
    assert_eq!(count(&db, "a"), 1, "step B never ran");
    let conn = Connection::open(&db).unwrap();
    assert_eq!(user_version(&conn).unwrap(), 1);
}

#[test]
fn a_backup_is_a_full_copy_named_after_the_old_version() {
    let (dir, db) = paths("migrate-backup");
    migrate(&dir, &db, &[A, B]).unwrap();
    let conn = Connection::open(&db).unwrap();
    let file = backup_to(&conn, &dir, 2).unwrap();
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with("anybot-v2-") && name.ends_with(".db"),
        "{name}"
    );
    assert_eq!(count(&file, "a"), 2);
}

#[test]
fn restoring_replaces_the_database_and_drops_its_side_files() {
    let (dir, db) = paths("migrate-restore");
    migrate(&dir, &db, &[A]).unwrap();
    let backup = backup_to(&Connection::open(&db).unwrap(), &dir, 1).unwrap();
    migrate(&dir, &db, &[A, B]).unwrap();
    assert_eq!(count(&db, "a"), 2);
    let wal = dir.join("anybot.db-wal");
    std::fs::write(&wal, b"stale").unwrap();
    restore(&db, &backup).unwrap();
    assert!(!wal.exists(), "a stale log would corrupt the restored file");
    assert_eq!(count(&db, "a"), 1);
}

#[test]
fn restoring_from_a_missing_backup_reports_the_database_path() {
    let (dir, db) = paths("migrate-restore-missing");
    let err = restore(&db, &dir.join("gone.db")).unwrap_err();
    assert!(
        matches!(&err, Error::Io { path, .. } if path == &db),
        "{err}"
    );
}

// A database that counted 0050 as step 42 skipped 0044 (12-04): the repair
// step brings back the machines tables and the host; on a whole database it
// changes nothing.
#[test]
fn the_repair_step_brings_back_skipped_machine_tables() {
    let at = |n: &str| MIGRATIONS.iter().position(|m| m.name == n).unwrap();
    let repair = at("0057_machines_repair");
    let (dir, db) = paths("migrate-repair");
    migrate(&dir, &db, &MIGRATIONS[..repair]).unwrap();
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch("DROP TABLE machine_pair; DROP TABLE machines;")
            .unwrap();
    }
    migrate(&dir, &db, &MIGRATIONS[..=repair]).unwrap();
    assert_eq!(count(&db, "machines"), 1);
    assert_eq!(count(&db, "machine_pair"), 0);

    let (dir2, db2) = paths("migrate-repair-whole");
    migrate(&dir2, &db2, MIGRATIONS).unwrap();
    assert_eq!(count(&db2, "machines"), 1);
}
