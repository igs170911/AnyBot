//! SQLite storage: one database file, forward-only migrations, an event table.

mod attachments;
mod auth;
mod backup;
mod blobs;
mod bot_pack;
mod bots;
mod browser;
mod browser_posts;
mod commands;
mod db;
mod error;
mod events;
mod face_presets;
mod files;
mod flows;
mod gate;
mod groups;
mod history;
mod https;
mod integrity;
#[cfg(test)]
mod invariants_notes_tests;
#[cfg(test)]
mod invariants_tests;
mod jobs;
mod machines;
mod mcp;
mod memory;
mod pack;
mod pages;
#[cfg(test)]
mod perf_fixture_tests;
mod plan_usage;
mod post_place;
mod prompt_chain;
mod providers;
mod push;
#[cfg(test)]
mod read_perf_tests;
mod search_index;
mod secrets;
mod send_words;
mod settings;
mod skills;
mod tasks;
mod threads;
mod tidy;
mod web_pictures;

#[cfg(any(test, feature = "test-support"))]
pub mod scratch;
#[cfg(test)]
mod test_support;

pub use anybot_core::links::{cut_link, links as links_in};
pub use attachments::{Attachment, image_mime};
pub use auth::Device;
pub use backup::{
    BackupInfo, Candidate, DAYS_KEPT, Made, RESTORE_DIR, WEEKS_KEPT, export_portable,
    finish_restore, inspect, is_compressed, kept, list_backups, prune_backups, stage_restore,
};
pub use blobs::{
    BLOB_DIR, BLOB_KEEP, BLOB_MIN, find_blob_in, get_blob_in, is_blob_hash, put_blob_in,
    sweep_blobs_in,
};
pub use bot_pack::PackUse;
pub use bots::purge::KEEP_DELETED_DAYS as BOT_KEEP_DELETED_DAYS;
pub use bots::{Bot, BotModel, NewBot};
pub use browser::{BrowserProfile, ProfileUse};
pub use browser_posts::{BrowserPost, DESKTOP_PROFILE, NewBrowserPost, PostFilter};
pub use db::{Db, MIGRATIONS, Migration};
pub use error::{Error, Result};
pub use events::{Event, NewEvent};
pub use face_presets::FacePreset;
pub use files::{
    FileFilter, FileRow, FileUsage, KINDS as FILE_KINDS, NewFile, TEMP_KEEP, TEMP_ORPHAN_KEEP,
    detect as detect_file_kind, should_drop_on_turn_end, temp_keep_duration,
};
pub use flows::{
    CalendarRun, Flow, FlowBy, FlowRun, FlowStep, FlowVersion, FlowWatch, VERSIONS_KEPT,
};
pub use gate::{GateRule, Hook, NewGateRule, Proposed, TEMPLATE as GATE_TEMPLATE, engine_rule};
pub use groups::Group;
pub use history::{Change, change_json};
pub use https::{CertRole, CertRow};
pub use jobs::Job;
pub use machines::{
    HOST_ID, Machine, PAIR_MAX_FAILS, PAIR_TTL_MS, PairError, hash_text, machine_ref,
    parse_machine_ref,
};
pub use mcp::{McpPatch, McpRow, NewMcp};
pub use memory::{
    ChunkHit, ChunkIn, ChunkVec, MemChunk, MemFilter, MemNote, MemSave, MemSource, MemStats,
    MemVersion, NoteLink, Origin, ToEmbed, title_key,
};
pub use pages::{PAGE_VERSIONS_KEPT, Page, PageFilter, PageSummary, PageVersion, SavePage};
pub use plan_usage::{ModelUse, PlanReading};
pub use post_place::{Repeat, names_an_article};
pub use prompt_chain::{PromptRow, rebuild as rebuild_prompt};
pub use providers::{NewProvider, Provider};
pub use push::{PushKind, PushSub};
pub use secrets::{
    CommandKeyHint, FileSource, Fill, KeySource, KeyState, Kind, LastUse, MAX_SITES, NewSecret,
    Redactor, Resolved, Revealed, SecretInfo, SecretPatch, Use, Vault, backup_key, check_fields,
};
pub use send_words::{JUST_SENT, SEND_WORDS, cut_link_told, is_send_word};
pub use settings::{Source, Target, ViewCtx};
pub use skills::{
    KEEP_DELETED_MS, MarketRow, NewPending, NewSkill, Pending, SkillFile, SkillOrigin, SkillRow,
    SkillStats, SkillUse, SkillVersion, hash_of,
};
pub use tasks::{DayUse, STUCK_MS, Step, TaskDetail, TaskFilter, TaskRow, ToolUse, UsageReport};
pub use threads::{
    BotActivity, BotState, Follow, ForkLink, LastCall, NowThread, SearchHit, Thread, ThreadLog,
    ThreadNeed, ThreadRow, TitleHit, TodoThread,
};
pub use tidy::{DETAIL_CAP, Tidied};
pub use web_pictures::WebPicture;

/// Name of the storage layer, used to prove the crate links.
pub fn name() -> &'static str {
    "store"
}
