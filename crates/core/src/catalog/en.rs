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
    ("err.not_found_skill", "Skill not found"),
    ("err.not_found_thread", "Chat not found"),
    ("err.not_found_group", "Section not found"),
    ("err.not_found_provider", "Service not found"),
    ("err.not_found_secret", "Secret not found"),
    ("err.not_found_file", "File not found"),
    ("err.not_found_note", "Note not found"),
    (
        "err.note_title",
        "A title is 1 to 80 characters on one line",
    ),
    ("err.note_taken", "A note with this title already exists"),
    (
        "err.note_scope",
        "A note with no owner can only be for all Bots",
    ),
    ("err.table_unreadable", "This spreadsheet could not be read"),
    ("err.archive_unreadable", "This archive could not be read"),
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
    (
        "err.workdir_root",
        "The work folder itself cannot be deleted",
    ),
    (
        "err.workdir_paths",
        "Pick between 1 and 500 items to delete",
    ),
    ("err.workdir_delete_failed", "It could not be deleted"),
    ("err.not_found_task", "Task not found"),
    ("err.not_found_device", "Device not found"),
    ("err.not_found_machine", "Machine not found"),
    (
        "err.machine_name_bad",
        "A machine needs a name; name and alias take at most 60 characters",
    ),
    (
        "err.machine_name_taken",
        "Another machine already has that name or alias",
    ),
    ("err.machine_host_fixed", "The host cannot be removed"),
    (
        "err.machine_offline",
        "That machine is offline, cannot switch to it",
    ),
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
    ("err.disk_full", "Disk space is low. The Bots are paused."),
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
    ("settings.appearance.theme.label", "Appearance"),
    (
        "settings.appearance.theme.help",
        "Light, dark, or follow the device.",
    ),
    ("settings.appearance.accent.label", "Accent"),
    (
        "settings.appearance.accent.help",
        "The colour of buttons, selected things and links.",
    ),
    ("settings.appearance.density.label", "Density"),
    (
        "settings.appearance.density.help",
        "Roomy or compact: compact has less space between things.",
    ),
    ("settings.appearance.chat.label", "Chat colour"),
    (
        "settings.appearance.chat.help",
        "Your message bubbles: the Bot's colour, or quiet grey.",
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
    ("settings.bot.machines.label", "Machines it may use"),
    (
        "settings.bot.machines.help",
        "The machines this Bot may use (the host always); one outside the list is asked about first.",
    ),
    ("settings.bot.machine_default.label", "Default machine"),
    (
        "settings.bot.machine_default.help",
        "Where each new conversation starts working; it can be switched in the chat.",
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
    (
        "settings.browser.open_wait_s.label",
        "Seconds to wait for a page",
    ),
    (
        "settings.browser.open_wait_s.help",
        "After a Bot opens an address it waits this long for the page to load, then reports how things stand.",
    ),
    ("settings.browser.max_tabs.label", "Tabs per run"),
    (
        "settings.browser.max_tabs.help",
        "The most tabs a Bot keeps open in one run; the one unused longest is closed first.",
    ),
    (
        "settings.screen.mask_sensitive.label",
        "Cover card numbers and codes",
    ),
    (
        "settings.screen.mask_sensitive.help",
        "When a Bot looks at the screen, card numbers and one-time codes are blacked out of the picture and the element list before the model gets them.",
    ),
    (
        "settings.browser.close_when_done.label",
        "Close the browser when done",
    ),
    (
        "settings.browser.close_when_done.help",
        "When a run ends and nothing else uses the browser, quit it (logins are kept).",
    ),
    (
        "settings.browser.confirm_s.label",
        "Seconds to confirm a post",
    ),
    (
        "settings.browser.confirm_s.help",
        "After a Bot sends something it re-reads the page for this long to see that it went out.",
    ),
    (
        "settings.browser.post_keep_days.label",
        "Days to keep the post log",
    ),
    (
        "settings.browser.post_keep_days.help",
        "A profile answers the same article only once within this many days.",
    ),
    ("settings.browser.source.label", "When there is no browser"),
    (
        "settings.browser.source.help",
        "When this computer has no Chrome-style browser: ask asks once, download fetches Chromium.",
    ),
    (
        "err.bad_browser_profile",
        "A profile name must be 1 to 60 characters",
    ),
    (
        "settings.files.office_command.label",
        "Program that turns Office files into PDF",
    ),
    (
        "settings.files.office_command.help",
        "Empty looks for LibreOffice in the usual places; off never converts and only lists the text.",
    ),
    ("settings.files.max_mb.label", "Largest file (MB)"),
    (
        "settings.files.max_mb.help",
        "The biggest file a Bot may hand over with send_file; a folder counts as its zip.",
    ),
    (
        "settings.files.temp_keep_hours.label",
        "Keep temporary screenshots (hours)",
    ),
    (
        "settings.files.temp_keep_hours.help",
        "How long intermediate screen or browser screenshots stay; 0 removes them as soon as the turn ends. Screenshots shown to you or sent with send_file are kept.",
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
    ("settings.bot.tools.manage.label", "Manage AnyBot"),
    (
        "settings.bot.tools.manage.help",
        "Let the Bot change AnyBot's settings, Bots and rules. Anything that widens permissions still asks you first.",
    ),
    ("settings.bot.permission_mode.label", "Permissions"),
    (
        "settings.bot.permission_mode.help",
        "Ask for everything, follow the rules, or allow everything.",
    ),
    ("settings.bot.skills.mode.label", "Skills"),
    (
        "settings.bot.skills.mode.help",
        "Know every skill, or only the ticked ones.",
    ),
    (
        "settings.bot.browser.post_check.label",
        "Check before posting",
    ),
    (
        "settings.bot.browser.post_check.help",
        "A model reads the words before they are sent; they stay back if it says no.",
    ),
    (
        "settings.bot.browser.post_rules.label",
        "Rules for the check",
    ),
    (
        "settings.bot.browser.post_rules.help",
        "The rules a post must follow, such as tone or what not to mention.",
    ),
    (
        "settings.bot.memory.curate.label",
        "Tidy memory in the background",
    ),
    (
        "settings.bot.memory.curate.help",
        "After a conversation goes quiet, write what is worth keeping into memory; off keeps only what you say outright.",
    ),
];
