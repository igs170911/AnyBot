//! English texts of the server's catalog.

pub(super) static TABLE: &[(&str, &str)] = &[
    ("err.unauthorized", "Please sign in"),
    ("err.internal", "Something went wrong on the server"),
    (
        "err.locked",
        "Too many wrong attempts. Try again in {seconds} s",
    ),
    ("err.password_set", "A password is already set"),
    (
        "err.password_short",
        "The password needs at least {n} characters",
    ),
    ("err.password_unset", "No password is set yet"),
    ("err.wrong_password", "Wrong password"),
    ("err.origin_forbidden", "This origin is not allowed"),
    ("err.not_found_bot", "Bot not found"),
    ("err.not_found_thread", "Chat not found"),
    ("err.not_found_group", "Section not found"),
    ("err.not_found_provider", "Service not found"),
    ("err.not_found_secret", "Secret not found"),
    ("err.not_found_file", "File not found"),
    ("err.table_unreadable", "This spreadsheet could not be read"),
    (
        "err.price_bad",
        "A price must be a number from 0 to 1,000,000",
    ),
    (
        "err.workdir_outside",
        "That place is not inside the work folder",
    ),
    (
        "err.workdir_offline",
        "This machine is offline, so its work folder cannot be shown",
    ),
    ("err.not_found_task", "Task not found"),
    ("err.not_found_device", "Device not found"),
    ("err.queued_gone", "That queued message is gone"),
    ("err.name_length", "The name must be 1 to 60 characters"),
    ("bot.copy_suffix", " (copy)"),
    ("bot.name_numbered", " ({n})"),
    ("err.not_found_change", "That change was not found"),
    (
        "err.pack_version",
        "This is not an AnyBot Bot file, or its version is unknown",
    ),
    ("err.pack_broken", "The Bot file is incomplete or damaged"),
    (
        "err.bot_name_length",
        "A Bot name must be 1 to 60 characters",
    ),
    ("err.bad_protocol", "Unknown protocol"),
    (
        "err.agent_no_key",
        "An external agent uses your login on the host and needs no key",
    ),
    ("err.bad_agent_kind", "Unknown kind of external agent"),
    (
        "err.provider_mode_switch",
        "A regular service cannot become an external agent, or the other way round",
    ),
    ("err.client_id_empty", "client_id must not be empty"),
    (
        "err.thread_busy",
        "The chat is busy, so this is not possible now",
    ),
    ("err.message_bad", "The message cannot be empty or too long"),
    (
        "err.attachment_missing",
        "Attachment not found. Please add it again",
    ),
    ("err.draft_long", "The draft is too long"),
    ("err.bad_secret_kind", "Unknown kind of secret"),
    ("err.bad_kind", "Unknown kind"),
    ("err.bad_template", "Unknown template"),
    (
        "err.desc_long",
        "The description can be at most 200 characters",
    ),
    (
        "err.instructions_long",
        "The instructions can be at most 20000 characters",
    ),
    ("err.pick_model", "Pick a model"),
    ("err.bad_thinking", "Unknown thinking level"),
    (
        "err.provider_no_model",
        "{provider} has no model called {model}",
    ),
    (
        "err.group_no_model",
        "A group chat has no model of its own; its members answer",
    ),
    (
        "err.fallback_needs_main",
        "Fallbacks only work with a main model",
    ),
    ("err.bad_subscription", "The subscription data is not valid"),
    (
        "err.push_off",
        "Notifications are not turned on for this device",
    ),
    (
        "err.push_gone",
        "The push service says this device's subscription expired. Turn notifications on again",
    ),
    (
        "err.push_refused",
        "The push service did not accept this notification",
    ),
    ("err.search_long", "The search text is too long"),
    ("err.bad_cert_kind", "kind must be cer or mobileconfig"),
    ("err.host_missing", "Missing Host header"),
    ("err.try_need", "Pick a model and write a question"),
    ("err.bad_cursor", "Invalid before value"),
    ("err.bad_bot_ref", "Unknown Bot"),
    ("err.need_bot", "A Bot must be given"),
    ("err.name_or_move", "Give name, or move as up or down"),
    ("err.teach_needed", "Write down how to do it"),
    ("err.answer_needed", "Write or pick an answer"),
    ("err.bad_choice", "Unknown choice"),
    ("err.card_answered", "This card no longer needs an answer"),
    ("err.file_too_big", "“{name}” is over 50 MB"),
    ("err.bot_name_taken", "A Bot called {name} already exists"),
    (
        "err.too_many_models",
        "At most one main model and three fallbacks",
    ),
    ("err.no_such_provider", "Service {id} not found"),
    (
        "err.provider_in_use",
        "These Bots still use this service: {bots}. Change their models first",
    ),
    (
        "err.bad_title",
        "A title can be at most 40 characters on one line",
    ),
    (
        "err.bad_group_name",
        "A section name must be 1 to 20 characters",
    ),
    (
        "err.group_name_taken",
        "A section with this name already exists",
    ),
    ("err.group_too_small", "A group chat needs at least 2 Bots"),
    (
        "err.bad_members",
        "Members must be Bots that are not deleted, each listed once",
    ),
    (
        "err.secret_unreadable",
        "Cannot decrypt the stored secret {id}",
    ),
    (
        "err.bad_target",
        "This setting cannot be set here: {detail}",
    ),
    ("err.tls_make", "Could not create the certificate: {detail}"),
    (
        "err.tls_config",
        "The certificate and key cannot be used together: {detail}",
    ),
    ("err.tls_missing", "There is no certificate yet"),
    (
        "err.cert_format",
        "The certificate format is wrong: {detail}",
    ),
    (
        "err.cert_no_block",
        "There is no CERTIFICATE block in the certificate",
    ),
    (
        "err.key_format",
        "The private key format is wrong: {detail}",
    ),
    (
        "err.cert_unreadable",
        "Cannot read this certificate: {detail}",
    ),
    (
        "err.bad_url",
        "The address must be a full URL starting with http:// or https://",
    ),
    ("err.bot_only_reset", "Only Bot settings can be reset"),
    ("err.bot_required", "This setting needs a Bot"),
    ("err.offline", "Cannot reach the server"),
    ("err.http", "Error {status}"),
    ("err.master_key", "Problem with the master key: {detail}"),
    ("err.no_such_change", "Setting change {id} not found"),
    ("err.setting_unknown", "No such setting: {key}"),
    (
        "err.setting_wrong_int",
        "Wrong type: a whole number is needed",
    ),
    ("err.setting_wrong_text", "Wrong type: text is needed"),
    ("err.setting_wrong_bool", "Wrong type: yes or no is needed"),
    ("err.setting_range", "Out of range: {min} to {max}"),
    ("err.setting_option", "Choose one of: {options}"),
    ("err.setting_timezone", "Unknown time zone"),
    (
        "push.test_body",
        "This is a test notification. If you can see it, notifications work.",
    ),
    ("push.done_body", "Done"),
    ("default.device_name", "Unnamed device"),
    ("default.file_name", "File"),
    ("template.blank.label", "Blank"),
    ("template.blank.description", "Write your own instructions"),
    ("template.blank.instructions", ""),
    ("template.research.label", "Research assistant"),
    (
        "template.research.description",
        "Look things up, sum up the key points",
    ),
    (
        "template.research.instructions",
        "You are a research assistant. Verify before you answer and cite your sources; say so when you are unsure. Give the conclusion first, then the evidence.",
    ),
    ("template.writing.label", "Writing partner"),
    (
        "template.writing.description",
        "Polish, brainstorm, rewrite",
    ),
    (
        "template.writing.instructions",
        "You are a writing partner. Keep the author's voice, change only what needs changing, and explain why.",
    ),
    ("template.computer.label", "Computer helper"),
    (
        "template.computer.description",
        "Organise files, operate the computer",
    ),
    (
        "template.computer.instructions",
        "You are a computer helper. Say what you are about to do before you do it, and always ask before deleting or overwriting files.",
    ),
    ("template.support.label", "Support assistant"),
    ("template.support.description", "Reply kindly and patiently"),
    (
        "template.support.instructions",
        "You are a support assistant. Be kind and patient, confirm the question before answering, and do not guess at what you do not know.",
    ),
    ("template.dev.label", "Coding assistant"),
    ("template.dev.description", "Read code, write code, debug"),
    (
        "template.dev.instructions",
        "You are a coding assistant. Read the existing code before changing it, keep changes small, and say how to verify them when done.",
    ),
    ("settings.server.port.label", "Port"),
    (
        "settings.server.port.help",
        "The port the server listens on. Restart for a change to take effect.",
    ),
    ("settings.server.bind.label", "Listen address"),
    (
        "settings.server.bind.help",
        "0.0.0.0 lets devices on your network connect; 127.0.0.1 allows only this computer.",
    ),
    ("settings.server.https.label", "https"),
    (
        "settings.server.https.help",
        "When on, the same port also serves https; when off, only http.",
    ),
    ("settings.system.timezone.label", "Time zone"),
    (
        "settings.system.timezone.help",
        "Leave empty to follow this computer; otherwise an IANA name such as Asia/Taipei.",
    ),
    (
        "settings.provider.connect_timeout_s.label",
        "Connect wait (s)",
    ),
    (
        "settings.provider.connect_timeout_s.help",
        "How many seconds to wait at most when connecting to a model service.",
    ),
    (
        "settings.provider.first_token_timeout_s.label",
        "Wait for first word (s)",
    ),
    (
        "settings.provider.first_token_timeout_s.help",
        "How long to wait after sending a question before giving up on a model that has not started.",
    ),
    (
        "settings.provider.idle_timeout_s.label",
        "Pause while answering (s)",
    ),
    (
        "settings.provider.idle_timeout_s.help",
        "If a model stops for longer than this while answering, treat it as disconnected.",
    ),
    ("settings.appearance.theme.label", "Appearance"),
    (
        "settings.appearance.theme.help",
        "Light, dark, or follow the device.",
    ),
    ("settings.device.last_bot.label", "Last opened Bot"),
    (
        "settings.device.last_bot.help",
        "The Bot this device opened last; it comes back to it. 0 means none yet.",
    ),
    (
        "settings.gate.ask_timeout_min.label",
        "Approval wait (minutes)",
    ),
    (
        "settings.gate.ask_timeout_min.help",
        "How long an approval card waits for an answer before it counts as a refusal.",
    ),
    ("settings.bot.work_dir.label", "Work folder"),
    (
        "settings.bot.work_dir.help",
        "Where the Bot reads, writes and runs commands; empty means ~/AnyBot/<Bot name>.",
    ),
    (
        "settings.files.env_strip.label",
        "Environment names removed for commands",
    ),
    (
        "settings.files.env_strip.help",
        "Environment variables whose name contains one of these (comma separated) are removed before a command runs.",
    ),
    ("settings.files.max_mb.label", "Largest file (MB)"),
    (
        "settings.files.max_mb.help",
        "The biggest file a Bot may hand over with send_file; a folder counts as its zip.",
    ),
    ("settings.appearance.language.label", "Interface language"),
    (
        "settings.appearance.language.help",
        "The language of the text on screen. The language a Bot answers in belongs in the Bot's instructions.",
    ),
    ("settings.bot.max_steps.label", "Max steps per run"),
    (
        "settings.bot.max_steps.help",
        "The most steps a Bot takes in one go before it stops.",
    ),
    ("settings.bot.tools.files.label", "Files"),
    (
        "settings.bot.tools.files.help",
        "Let the Bot read and write files on this computer.",
    ),
    ("settings.bot.tools.browser.label", "Browser"),
    (
        "settings.bot.tools.browser.help",
        "Let the Bot open web pages and look things up.",
    ),
    ("settings.bot.tools.screen.label", "Screen"),
    (
        "settings.bot.tools.screen.help",
        "Let the Bot see the screen and use the mouse and keyboard.",
    ),
    ("settings.bot.permission_mode.label", "Permissions"),
    (
        "settings.bot.permission_mode.help",
        "Ask for everything, follow the rules, or allow everything.",
    ),
    ("settings.bot.max_threads.label", "Chats at once"),
    (
        "settings.bot.max_threads.help",
        "The most chats one Bot may run at the same time.",
    ),
    ("settings.bot.stuck_action.label", "When stuck"),
    (
        "settings.bot.stuck_action.help",
        "When it keeps repeating the same action or error: ask me, try another way, or stop.",
    ),
    ("settings.bot.stuck_count.label", "Stuck after"),
    (
        "settings.bot.stuck_count.help",
        "How many identical tool calls, or the same error in a row, count as stuck.",
    ),
    (
        "settings.bot.summary_start_pct.label",
        "Start summarising at (%)",
    ),
    (
        "settings.bot.summary_start_pct.help",
        "When a chat has used this percentage, start summarising it in the background.",
    ),
    ("settings.bot.summary_stop_pct.label", "Must wait at (%)"),
    (
        "settings.bot.summary_stop_pct.help",
        "When a chat has used this percentage and the summary is not ready, stop and wait.",
    ),
    ("settings.bot.keep_messages.label", "Messages kept verbatim"),
    (
        "settings.bot.keep_messages.help",
        "When summarising, the latest messages are always kept as written.",
    ),
    (
        "settings.bot.context_tokens.label",
        "Model context length (tokens)",
    ),
    (
        "settings.bot.context_tokens.help",
        "Used for the chat-length percentage; enter how much the model can read at once.",
    ),
    ("settings.bot.summary_model.label", "Summary model"),
    (
        "settings.bot.summary_model.help",
        "The model used to summarise long chats; empty means the same as the Bot.",
    ),
    ("settings.bot.memory_curate.label", "Curate memory"),
    (
        "settings.bot.memory_curate.help",
        "After a chat, let the Bot tidy what it should remember.",
    ),
    ("settings.bot.post_check.label", "Check afterwards"),
    (
        "settings.bot.post_check.help",
        "Check the result once more when done.",
    ),
];
