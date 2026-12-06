//! The words of an old-data import the server writes itself (wiki 22), in English.

pub(super) static TABLE: &[(&str, &str)] = &[
    ("import.numbered", " ({n})"),
    ("import.strengths", "Good at: "),
    ("import.not_for", "Not for: "),
    ("import.memory_title", "Memory from the old version"),
    ("import.about_you_title", "From the old version: about you"),
    (
        "import.page_times",
        "Created {created}, last changed {updated}",
    ),
    (
        "import.page_unknown_bot",
        "Author: an unknown Bot (gone in the old version)",
    ),
    ("import.page_history", "History"),
    ("import.page_version", "Version {n} ({when})"),
    ("import.report_title", "Old version import report"),
    ("import.report_folder", "Folder: {folder}"),
    ("import.report_made", "Imported"),
    (
        "import.report_already",
        "{n} more were imported before and skipped this time.",
    ),
    ("import.report_todo", "For you to do"),
    ("import.report_left", "Left behind"),
    ("import.kind_providers", "Model services"),
    ("import.kind_keys", "Keys"),
    ("import.kind_bots", "Bots"),
    ("import.kind_threads", "Conversations"),
    ("import.kind_messages", "Messages"),
    ("import.kind_memories", "Memories"),
    ("import.kind_skills", "Skills (waiting for you)"),
    ("import.kind_secrets", "Secrets"),
    ("import.kind_pages", "Pages (as files)"),
    ("import.kind_mcp", "MCP connectors (to restore)"),
    ("import.kind_other", "Routines and more (as JSON)"),
    (
        "import.todo_key",
        "Type the key of \"{service}\" again (the old key did not open)",
    ),
    (
        "import.todo_relogin",
        "Sign in to websites again in the new browser (old sign-ins do not move)",
    ),
    (
        "import.todo_rules",
        "Check permissions: every Bot follows the rules; the {n} old rules and allow switches were not carried over",
    ),
    (
        "import.todo_skill",
        "Skill \"{name}\" waits for you to install it",
    ),
    ("import.todo_refused", "\"{name}\" was not imported: {code}"),
    ("import.todo_none", "Nothing"),
    (
        "import.left_browser_keys",
        "Browser sign-ins are sealed with the old computer's keyring and would not open here",
    ),
    (
        "import.left_cache",
        "A cache; the new version builds its own",
    ),
    ("import.left_temporary", "Temporary things"),
    (
        "import.left_lan_cert",
        "The LAN certificate; the new version has its own",
    ),
    ("import.left_later", "The Bot's computer comes later"),
    (
        "import.left_account",
        "Account sign-ins; the new version uses other ways",
    ),
    (
        "import.left_copy_of_brain",
        "A copy of the brain: not read, not touched; deleting it is up to you",
    ),
    (
        "import.left_chatgpt",
        "The ChatGPT sign-in does not move; the new version uses Codex CLI",
    ),
];
