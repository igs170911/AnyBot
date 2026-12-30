//! Forward-only migrations with a backup before every upgrade.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};

use crate::error::{Error, Result};

/// One schema step.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// File name, for error messages.
    pub name: &'static str,
    /// SQL to run.
    pub sql: &'static str,
}

/// All migrations, in the order they reached main (append only: a branch's
/// migrations go after everything already on main, whatever their number;
/// the number is only a name). Version N means the first N were applied.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        name: "0001_events",
        sql: include_str!("../../migrations/0001_events.sql"),
    },
    Migration {
        name: "0002_settings",
        sql: include_str!("../../migrations/0002_settings.sql"),
    },
    Migration {
        name: "0003_auth",
        sql: include_str!("../../migrations/0003_auth.sql"),
    },
    Migration {
        name: "0004_providers",
        sql: include_str!("../../migrations/0004_providers.sql"),
    },
    Migration {
        name: "0005_secrets",
        sql: include_str!("../../migrations/0005_secrets.sql"),
    },
    Migration {
        name: "0006_bots",
        sql: include_str!("../../migrations/0006_bots.sql"),
    },
    Migration {
        name: "0007_provider_restrict",
        sql: include_str!("../../migrations/0007_provider_restrict.sql"),
    },
    Migration {
        name: "0008_threads",
        sql: include_str!("../../migrations/0008_threads.sql"),
    },
    Migration {
        name: "0009_thread_meta",
        sql: include_str!("../../migrations/0009_thread_meta.sql"),
    },
    Migration {
        name: "0010_chat_search",
        sql: include_str!("../../migrations/0010_chat_search.sql"),
    },
    Migration {
        name: "0011_read_floor",
        sql: include_str!("../../migrations/0011_read_floor.sql"),
    },
    Migration {
        name: "0012_bot_groups",
        sql: include_str!("../../migrations/0012_bot_groups.sql"),
    },
    Migration {
        name: "0013_group_chats",
        sql: include_str!("../../migrations/0013_group_chats.sql"),
    },
    Migration {
        name: "0014_agent_providers",
        sql: include_str!("../../migrations/0014_agent_providers.sql"),
    },
    Migration {
        name: "0015_agent_test_state",
        sql: include_str!("../../migrations/0015_agent_test_state.sql"),
    },
    Migration {
        name: "0016_provider_plan",
        sql: include_str!("../../migrations/0016_provider_plan.sql"),
    },
    Migration {
        name: "0018_drafts_last_thread",
        sql: include_str!("../../migrations/0018_drafts_last_thread.sql"),
    },
    Migration {
        name: "0019_attachments",
        sql: include_str!("../../migrations/0019_attachments.sql"),
    },
    Migration {
        name: "0020_test_message",
        sql: include_str!("../../migrations/0020_test_message.sql"),
    },
    Migration {
        name: "0021_https_certs",
        sql: include_str!("../../migrations/0021_https_certs.sql"),
    },
    Migration {
        name: "0022_push",
        sql: include_str!("../../migrations/0022_push.sql"),
    },
    Migration {
        name: "0023_secrets_kinds",
        sql: include_str!("../../migrations/0023_secrets_kinds.sql"),
    },
    Migration {
        name: "0024_face_presets",
        sql: include_str!("../../migrations/0024_face_presets.sql"),
    },
    Migration {
        name: "0025_gate",
        sql: include_str!("../../migrations/0025_gate.sql"),
    },
    Migration {
        name: "0026_tasks_files",
        sql: include_str!("../../migrations/0026_tasks_files.sql"),
    },
    Migration {
        name: "0027_secret_meta",
        sql: include_str!("../../migrations/0027_secret_meta.sql"),
    },
    Migration {
        name: "0028_command_groups",
        sql: include_str!("../../migrations/0028_command_groups.sql"),
    },
    Migration {
        name: "0029_harmless_tools",
        sql: include_str!("../../migrations/0029_harmless_tools.sql"),
    },
    Migration {
        name: "0030_attachment_blobs",
        sql: include_str!("../../migrations/0030_attachment_blobs.sql"),
    },
    Migration {
        name: "0031_cut_settings",
        sql: include_str!("../../migrations/0031_cut_settings.sql"),
    },
    Migration {
        name: "0032_skills",
        sql: include_str!("../../migrations/0032_skills.sql"),
    },
    Migration {
        name: "0033_skill_harmless",
        sql: include_str!("../../migrations/0033_skill_harmless.sql"),
    },
    Migration {
        name: "0034_browser",
        sql: include_str!("../../migrations/0034_browser.sql"),
    },
    Migration {
        name: "0035_browser_click_type",
        sql: include_str!("../../migrations/0035_browser_click_type.sql"),
    },
    Migration {
        name: "0036_memory",
        sql: include_str!("../../migrations/0036_memory.sql"),
    },
    Migration {
        name: "0037_browser_posts",
        sql: include_str!("../../migrations/0037_browser_posts.sql"),
    },
    Migration {
        name: "0038_skill_pending",
        sql: include_str!("../../migrations/0038_skill_pending.sql"),
    },
    Migration {
        name: "0039_skill_market",
        sql: include_str!("../../migrations/0039_skill_market.sql"),
    },
    Migration {
        name: "0041_memory_curate",
        sql: include_str!("../../migrations/0041_memory_curate.sql"),
    },
    Migration {
        name: "0042_save_skill_harmless",
        sql: include_str!("../../migrations/0042_save_skill_harmless.sql"),
    },
    Migration {
        name: "0043_provider_soft_delete",
        sql: include_str!("../../migrations/0043_provider_soft_delete.sql"),
    },
    Migration {
        name: "0044_machines",
        sql: include_str!("../../migrations/0044_machines.sql"),
    },
    Migration {
        name: "0045_thread_machine",
        sql: include_str!("../../migrations/0045_thread_machine.sql"),
    },
    Migration {
        name: "0046_use_machine_harmless",
        sql: include_str!("../../migrations/0046_use_machine_harmless.sql"),
    },
    Migration {
        name: "0050_ask_bot_allowed",
        sql: include_str!("../../migrations/0050_ask_bot_allowed.sql"),
    },
    Migration {
        name: "0047_rules",
        sql: include_str!("../../migrations/0047_rules.sql"),
    },
    Migration {
        name: "0048_builtin_text_rules",
        sql: include_str!("../../migrations/0048_builtin_text_rules.sql"),
    },
    Migration {
        name: "0049_propose_rule",
        sql: include_str!("../../migrations/0049_propose_rule.sql"),
    },
    Migration {
        name: "0056_asked_by_bot",
        sql: include_str!("../../migrations/0056_asked_by_bot.sql"),
    },
    Migration {
        name: "0051_screen_rules",
        sql: include_str!("../../migrations/0051_screen_rules.sql"),
    },
    Migration {
        name: "0057_machines_repair",
        sql: include_str!("../../migrations/0057_machines_repair.sql"),
    },
    Migration {
        name: "0058_files_temp",
        sql: include_str!("../../migrations/0058_files_temp.sql"),
    },
    Migration {
        name: "0060_flows",
        sql: include_str!("../../migrations/0060_flows.sql"),
    },
    Migration {
        name: "0061_jobs",
        sql: include_str!("../../migrations/0061_jobs.sql"),
    },
    Migration {
        name: "0062_flow_missed_index",
        sql: include_str!("../../migrations/0062_flow_missed_index.sql"),
    },
    Migration {
        name: "0063_flow_hooks",
        sql: include_str!("../../migrations/0063_flow_hooks.sql"),
    },
    Migration {
        name: "0064_workflow_harmless",
        sql: include_str!("../../migrations/0064_workflow_harmless.sql"),
    },
    Migration {
        name: "0065_drop_flow_missed_index",
        sql: include_str!("../../migrations/0065_drop_flow_missed_index.sql"),
    },
    Migration {
        name: "0066_imports",
        sql: include_str!("../../migrations/0066_imports.sql"),
    },
    Migration {
        name: "0067_memory_vectors",
        sql: include_str!("../../migrations/0067_memory_vectors.sql"),
    },
    Migration {
        name: "0068_event_kind_indexes",
        sql: include_str!("../../migrations/0068_event_kind_indexes.sql"),
    },
    Migration {
        name: "0069_unverified_retry",
        sql: include_str!("../../migrations/0069_unverified_retry.sql"),
    },
    Migration {
        name: "0070_mcp",
        sql: include_str!("../../migrations/0070_mcp.sql"),
    },
    Migration {
        name: "0071_pending_skill_bots",
        sql: include_str!("../../migrations/0071_pending_skill_bots.sql"),
    },
    Migration {
        name: "0073_react_harmless",
        sql: include_str!("../../migrations/0073_react_harmless.sql"),
    },
    Migration {
        name: "0074_thread_rewrites",
        sql: include_str!("../../migrations/0074_thread_rewrites.sql"),
    },
    Migration {
        name: "0075_event_search",
        sql: include_str!("../../migrations/0075_event_search.sql"),
    },
    Migration {
        name: "0076_detail_size",
        sql: include_str!("../../migrations/0076_detail_size.sql"),
    },
    Migration {
        name: "0077_search_packed",
        sql: include_str!("../../migrations/0077_search_packed.sql"),
    },
    Migration {
        name: "0078_unpacked_index",
        sql: include_str!("../../migrations/0078_unpacked_index.sql"),
    },
    Migration {
        name: "0079_search_one_update",
        sql: include_str!("../../migrations/0079_search_one_update.sql"),
    },
    Migration {
        name: "0080_pages",
        sql: include_str!("../../migrations/0080_pages.sql"),
    },
    Migration {
        name: "0081_unpacked_bytes",
        sql: include_str!("../../migrations/0081_unpacked_bytes.sql"),
    },
    Migration {
        name: "0082_search_lean",
        sql: include_str!("../../migrations/0082_search_lean.sql"),
    },
    Migration {
        name: "0083_usage_cache",
        sql: include_str!("../../migrations/0083_usage_cache.sql"),
    },
    Migration {
        name: "0084_task_cache",
        sql: include_str!("../../migrations/0084_task_cache.sql"),
    },
    Migration {
        name: "0085_usage_outside",
        sql: include_str!("../../migrations/0085_usage_outside.sql"),
    },
    Migration {
        name: "0086_device_ip",
        sql: include_str!("../../migrations/0086_device_ip.sql"),
    },
    Migration {
        name: "0087_flow_watches",
        sql: include_str!("../../migrations/0087_flow_watches.sql"),
    },
    Migration {
        name: "0088_mcp_sign_in",
        sql: include_str!("../../migrations/0088_mcp_sign_in.sql"),
    },
    Migration {
        name: "0089_web_pictures",
        sql: include_str!("../../migrations/0089_web_pictures.sql"),
    },
    Migration {
        name: "0090_thread_project",
        sql: include_str!("../../migrations/0090_thread_project.sql"),
    },
    Migration {
        name: "0091_project_check",
        sql: include_str!("../../migrations/0091_project_check.sql"),
    },
    Migration {
        name: "0092_review_harmless",
        sql: include_str!("../../migrations/0092_review_harmless.sql"),
    },
    Migration {
        name: "0093_skill_use_outcomes",
        sql: include_str!("../../migrations/0093_skill_use_outcomes.sql"),
    },
    Migration {
        name: "0094_skill_slash_visible",
        sql: include_str!("../../migrations/0094_skill_slash_visible.sql"),
    },
];

/// Apply the connection pragmas shared by all connections.
pub(crate) fn set_pragmas(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    // the log shrinks back to this after a checkpoint, so it never stays as big as a burst made it
    conn.pragma_update(None, "journal_size_limit", 64 * 1024 * 1024)?;
    Ok(())
}

pub(crate) fn user_version(conn: &Connection) -> Result<u32> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

fn latest(migrations: &[Migration]) -> u32 {
    u32::try_from(migrations.len()).unwrap_or(u32::MAX)
}

/// Bring the database at `db_path` up to date; returns the final version.
pub(crate) fn migrate(data_dir: &Path, db_path: &Path, migrations: &[Migration]) -> Result<u32> {
    let existed = db_path.exists();
    let conn = Connection::open(db_path)?;
    set_pragmas(&conn)?;
    // a migration may read a body kept compressed (0079)
    crate::pack::register(&conn)?;
    let old = user_version(&conn)?;
    let target = latest(migrations);
    if old > target {
        return Err(Error::TooNew {
            found: old,
            known: target,
        });
    }
    if old == target {
        return Ok(old);
    }
    let backup = if existed && old > 0 {
        Some(backup_to(&conn, data_dir, old)?)
    } else {
        None
    };
    let skip = usize::try_from(old).unwrap_or(0);
    for (i, m) in migrations.iter().enumerate().skip(skip) {
        if let Err(source) = apply(&conn, m, u32::try_from(i + 1).unwrap_or(u32::MAX)) {
            drop(conn);
            if let Some(backup) = backup {
                restore(db_path, &backup).map_err(|e| Error::RestoreFailed {
                    name: m.name,
                    backup,
                    restore: e.to_string(),
                })?;
            }
            return Err(Error::Migration {
                name: m.name,
                source,
            });
        }
    }
    Ok(target)
}

/// One migration in one transaction. Foreign keys are off while it runs (a
/// table that others point to can only be rebuilt that way) and checked
/// before it commits, so a migration can never leave a dangling reference.
fn apply(conn: &Connection, m: &Migration, version: u32) -> rusqlite::Result<()> {
    conn.pragma_update(None, "foreign_keys", false)?;
    let done = (|| {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(m.sql)?;
        let broken: Option<String> = tx
            .query_row("PRAGMA foreign_key_check", [], |r| r.get(0))
            .optional()?;
        if let Some(table) = broken {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
                Some(format!("foreign key broken in {table}")),
            ));
        }
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()
    })();
    conn.pragma_update(None, "foreign_keys", true)?;
    done
}

fn backup_to(conn: &Connection, data_dir: &Path, old: u32) -> Result<PathBuf> {
    let dir = data_dir.join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let file = dir.join(format!("anybot-v{old}-{stamp}.db"));
    let file_str = file.to_string_lossy().into_owned();
    conn.execute("VACUUM INTO ?1", [file_str])?;
    Ok(file)
}

fn restore(db_path: &Path, backup: &Path) -> Result<()> {
    for suffix in ["-wal", "-shm"] {
        let mut side = db_path.as_os_str().to_owned();
        side.push(suffix);
        let side = PathBuf::from(side);
        if side.exists() {
            std::fs::remove_file(&side).map_err(|e| Error::io(&side, e))?;
        }
    }
    std::fs::copy(backup, db_path).map_err(|e| Error::io(db_path, e))?;
    Ok(())
}

#[cfg(test)]
#[path = "migrate_tests.rs"]
mod tests;
