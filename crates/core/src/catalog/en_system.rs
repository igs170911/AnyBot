//! English texts of the time zone, backups and updates (FR-set-14, 22～27).

pub(super) static TABLE: &[(&str, &str)] = &[
    ("settings.system.timezone.label", "Time zone"),
    (
        "settings.system.timezone.help",
        "The Bot's today, the journal, schedules and backups follow this time zone",
    ),
    (
        "err.setting_bad_timezone",
        "No such time zone; pick one from the list",
    ),
    (
        "err.backup_not_db",
        "This is not a backup file (not an SQLite database)",
    ),
    (
        "err.backup_broken",
        "The backup file is damaged and cannot be read",
    ),
    ("err.backup_not_anybot", "This is not an AnyBot backup"),
    (
        "err.backup_too_new",
        "This backup was made by a newer AnyBot; update first",
    ),
    (
        "err.restore_wrong_key",
        "Wrong recovery key: the secrets do not open",
    ),
    (
        "err.restore_need_key",
        "This backup is from another computer; enter its recovery key",
    ),
    ("err.backup_not_found", "That backup is not there"),
    (
        "err.backup_dir_bad",
        "Write the whole path of the folder (starting with /)",
    ),
    ("settings.backup.auto.label", "Back up every day"),
    (
        "settings.backup.auto.help",
        "Back everything up at the time below",
    ),
    ("settings.backup.time.label", "Time"),
    (
        "settings.backup.time.help",
        "When to back up each day, 24-hour clock",
    ),
    ("settings.backup.dir.label", "Folder"),
    (
        "settings.backup.dir.help",
        "Empty keeps them in backups/ of the data folder; an external disk or NAS works too",
    ),
    (
        "err.backup_time_bad",
        "Write the time like 04:00 (24-hour clock)",
    ),
    (
        "err.backup_failed",
        "The backup was not made; the reason is under the last backup",
    ),
    ("settings.update.auto_check.label", "Check every day"),
    (
        "settings.update.auto_check.help",
        "A yellow dot appears by Manage when there is a new version; it installs only when you press Update",
    ),
    ("settings.update.source.label", "Update source"),
    (
        "settings.update.source.help",
        "The address that publishes latest.json",
    ),
    (
        "err.update_source_bad",
        "The update source must start with http:// or https://",
    ),
    ("err.update_no_source", "No update source is set"),
    ("err.update_download", "Download failed: {detail}"),
    (
        "err.update_bad_signature",
        "The release list is not signed by AnyBot; nothing was updated",
    ),
    (
        "err.update_bad_list",
        "The release list cannot be read: {detail}",
    ),
    (
        "err.update_no_file",
        "This release has no program for this computer ({detail})",
    ),
    (
        "err.update_too_big",
        "The file is larger than the list says; nothing was updated",
    ),
    (
        "err.update_bad_checksum",
        "The downloaded file does not match the list; nothing was updated",
    ),
    (
        "err.update_wont_run",
        "The new version does not start here; nothing was updated ({detail})",
    ),
    (
        "err.update_replace",
        "Cannot replace the program file: {detail}",
    ),
    ("err.update_busy", "An update is in progress"),
    ("err.update_none", "Already the latest version"),
    (
        "err.update_hand_cannot",
        "This hand cannot update itself; run the installer on it again",
    ),
    ("err.update_hand_none", "No hand needs an update"),
    (
        "err.needs_busy",
        "Already installing; wait for it to finish",
    ),
    (
        "err.chromium_unavailable",
        "There is no Chromium to download for this platform",
    ),
    ("err.chromium_download_failed", "Download failed: {why}"),
    (
        "settings.memory.embed.source.label",
        "Memory embedding source",
    ),
    (
        "settings.memory.embed.source.help",
        "Built-in, Ollama on your network, or OpenAI-compatible embeddings; changed on the memory page",
    ),
    (
        "settings.memory.embed.provider.label",
        "Service of the embedding model",
    ),
    (
        "settings.memory.embed.provider.help",
        "Uses a service already set up on the Models page (address and key are kept there)",
    ),
    ("settings.memory.embed.model.label", "Embedding model name"),
    (
        "settings.memory.embed.model.help",
        "For example bge-m3, nomic-embed-text",
    ),
    (
        "err.embed_model_bad",
        "The model name must be short and have no control characters",
    ),
    (
        "err.embed_need_provider",
        "Pick a model service and type a model name",
    ),
    (
        "err.embed_provider_gone",
        "The chosen model service no longer exists",
    ),
    (
        "err.embed_provider_kind",
        "This service is not an API service; it cannot make embeddings",
    ),
    (
        "err.embed_builtin_no_test",
        "The built-in model needs no test",
    ),
    (
        "err.embed_bad_answer",
        "The service sent embeddings that do not fit ({what})",
    ),
];
