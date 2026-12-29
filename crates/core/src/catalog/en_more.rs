//! More English texts of the server's catalog (same keys as `zh_tw_more`).

pub(super) static TABLE: &[(&str, &str)] = &[
    ("err.turn_not_interrupted", "That turn was not interrupted"),
    (
        "err.nothing_to_summarize",
        "There is nothing to summarize yet",
    ),
    ("err.no_model", "This Bot has no model yet"),
    (
        "err.btw_group",
        "A group chat has no side questions; ask in the chat of one of its Bots",
    ),
    ("err.summary_empty", "The model did not write a summary"),
    ("err.summarize_failed", "Summarizing failed: {why}"),
    ("err.bad_emoji", "That reaction is not valid"),
    (
        "err.regenerate_not_last",
        "Only the last answer can be regenerated",
    ),
    (
        "err.resend_already_answered",
        "The last message already has a reply",
    ),
    (
        "err.master_key_format",
        "The stored master key has the wrong format",
    ),
    ("err.master_key_unreadable", "Cannot read {path}: {why}"),
    ("err.keyring_unusable", "The keyring is not usable: {why}"),
    (
        "err.keyring_forgot",
        "The keyring did not keep the master key",
    ),
    ("err.master_key_encrypt", "Encryption failed"),
    (
        "err.master_key_lost",
        "The master key is missing, so the saved secrets cannot be opened; a new one is not made automatically",
    ),
    ("err.master_key_none", "There is no master key yet"),
    (
        "err.recovery_convert",
        "Cannot turn the key into recovery words: {why}",
    ),
    ("err.recovery_bad", "The recovery key is not right: {why}"),
    ("err.recovery_need_24", "It needs 24 words"),
    (
        "err.recovery_wrong_key",
        "This recovery key cannot open the secrets here; nothing was changed",
    ),
    (
        "err.placeholder_unclosed",
        "\"{{secret:\" is missing its closing }}",
    ),
    ("err.placeholder_unknown", "No command key named \"{name}\""),
    (
        "err.secret_name_empty",
        "The name cannot be empty or start or end with a space",
    ),
    (
        "err.secret_name_long",
        "The name can have at most 40 characters",
    ),
    (
        "err.secret_name_braces",
        "The name cannot contain curly braces",
    ),
    (
        "err.secret_env_bad",
        "An environment variable name can only use letters, digits and underscores, and cannot start with a digit",
    ),
    (
        "err.secret_fields_bad",
        "The content is not in the right format",
    ),
    ("err.secret_sites_many", "At most 10 websites"),
    (
        "err.secret_site_long",
        "The website address is too long (200 characters at most)",
    ),
    ("err.secret_login_password", "The password cannot be empty"),
    (
        "err.secret_totp_bad",
        "The two-step key is not valid: use letters A-Z and digits 2-7, or an otpauth:// link",
    ),
    (
        "err.secret_card_number",
        "The card number must be 12 to 19 digits",
    ),
    (
        "err.secret_card_luhn",
        "The card number did not pass the check; please look for a typo",
    ),
    (
        "err.secret_card_expiry",
        "The expiry must look like MM/YY, for example 12/29",
    ),
    ("err.secret_card_cvv", "The security code is 3 or 4 digits"),
    (
        "err.secret_card_locked",
        "The card number cannot change once saved; delete the card and add it again",
    ),
    (
        "err.secret_contact_empty",
        "Fill in at least one of name, address, phone and email",
    ),
    ("err.secret_contact_email", "The email needs an @"),
    (
        "err.secret_contact_phone",
        "A phone number may only have digits and + - ( ) spaces",
    ),
    (
        "err.secret_import_empty",
        "Nothing in the file could be read",
    ),
    ("err.secret_import_many", "At most 2000 lines in one import"),
    ("err.secret_value_empty", "The value cannot be empty"),
    ("err.probe_empty", "Type a sentence to look for first"),
    (
        "err.secret_name_taken",
        "A command key with this name already exists",
    ),
    ("err.used_by_service", "Model service: {name}"),
    ("err.used_by_https", "https certificate"),
    ("err.used_by_push", "Push notifications"),
    (
        "err.secret_kind_unsupported",
        "This kind of secret cannot be added yet",
    ),
    (
        "err.master_key_no_edit",
        "The master key is not usable, so the value cannot be changed",
    ),
    (
        "err.secret_in_use",
        "\"{name}\" is still in use ({used}) and cannot be deleted",
    ),
    ("err.secret_not_allowed", "This Bot may not use \"{name}\""),
    (
        "err.secret_not_fillable",
        "\"{name}\" cannot be filled into a web page",
    ),
    ("err.attachment_id_bad", "The attachment id is not valid"),
    ("err.face_shape", "Unknown shape"),
    ("err.face_accessory", "Unknown accessory"),
    ("err.face_color", "A colour must look like #f2c14e"),
    ("err.face_format", "The face has the wrong format"),
    ("err.face_layer_alpha", "Unknown transparency"),
    ("err.face_layer_expression", "Unknown expression"),
    ("err.face_layer_state", "Unknown state"),
    ("err.face_layer_eyes", "Unknown eyes"),
    ("err.face_layer_mouth", "Unknown mouth"),
    ("err.face_layer_slot", "Unknown accessory slot"),
    ("err.face_layer_item", "Unknown accessory"),
    ("err.face_layer_pattern", "Unknown pattern"),
    (
        "err.preset_name_length",
        "The name needs 1 to 40 characters",
    ),
    ("err.not_found_preset", "That style was not found"),
    (
        "err.not_found_browser_profile",
        "That profile was not found",
    ),
    ("err.browser_not_open", "The Bot has no page open"),
    ("err.screen_not_taken", "Take over first"),
    (
        "err.screen_input",
        "That input could not be sent to the screen",
    ),
    ("err.screen_stops_sharing", "That would stop the sharing"),
    (
        "err.screen_none",
        "This machine cannot operate its screen right now",
    ),
    (
        "err.screen_stream",
        "The live picture could not start: {why}",
    ),
    ("err.browser_not_taken", "Take over first"),
    ("err.browser_input", "That input could not be sent"),
    (
        "err.input_timeout",
        "The page did not answer in time; that input was not sent",
    ),
    ("err.service_gone", "This service no longer exists"),
    (
        "err.kind_temporary",
        "The service is busy, please try again shortly",
    ),
    ("err.kind_quota_exceeded", "The quota is used up"),
    ("err.kind_auth_invalid", "The key is wrong or has no access"),
    ("err.kind_unreachable", "Cannot reach this service"),
    (
        "err.kind_context_too_long",
        "The content is too long for the model",
    ),
    (
        "err.kind_unsupported",
        "The service or model does not support this",
    ),
    ("err.kind_other", "The service returned an error"),
    ("err.kind_http", "{kind} (HTTP {status})"),
    ("err.provider_said", "{what}: {said}"),
    (
        "err.agent_missing",
        "The command {program} was not found on this computer",
    ),
    ("err.agent_no_answer", "The agent did not answer"),
    (
        "err.agent_model_unchanged",
        "This agent cannot switch to the model {model}; it uses its default",
    ),
    ("err.agent_error", "The agent reported an error: {why}"),
    ("err.agent_gone", "The agent ended without answering"),
    (
        "err.agent_gone_tail",
        "The agent ended without answering: {tail}",
    ),
    ("err.agent_slow", "The agent took too long to answer"),
    ("err.agent_no_session", "The agent gave no session id"),
    (
        "err.agent_no_answer_60",
        "The agent did not answer within 60 seconds",
    ),
    (
        "err.agent_stalled",
        "{name} produced no output for too long and was stopped",
    ),
    ("err.agent_exited", "The agent process ended suddenly"),
    (
        "err.agent_exited_tail",
        "The agent process ended suddenly: {tail}",
    ),
    (
        "err.agent_acted_unasked",
        "{name} did something without asking first. That is outside what this Bot may do unasked, so it was stopped (what it already did is not undone). To let it: open this Bot's Permissions and allow this kind of action, or switch the mode to Allow all, then send another message.",
    ),
    (
        "err.agent_acted_unasked_what",
        "{name} did \"{what}\" without asking first. That is outside what this Bot may do unasked, so it was stopped (what it already did is not undone). To let it: open this Bot's Permissions and allow this kind of action, or switch the mode to Allow all, then send another message.",
    ),
    (
        "err.agent_step_blocked",
        "AnyBot blocked this step; you did not refuse it: {what}. Reason: {why}.",
    ),
    (
        "err.agent_block_own_data",
        "AnyBot's own data, protected places and settings files that run commands automatically cannot be changed; put files in this Bot's work folder",
    ),
    (
        "err.agent_block_rule",
        "This Bot's Permissions rules do not allow this kind of action; change them in Permissions to allow it",
    ),
    (
        "err.agent_block_plan",
        "A plan is being written and nothing acts until it ends; finish the plan first",
    ),
    (
        "err.agent_sandbox_blocked",
        "{name} cannot run commands or write files on this computer yet: the system does not allow its sandbox. Go to Manage › System › This computer, press Install and type this computer's password",
    ),
    (
        "err.agent_login",
        "{name} is not signed in. Run {login} on this computer",
    ),
    (
        "err.agent_workdir",
        "Cannot create the working folder: {why}",
    ),
    ("err.agent_spawn", "Cannot start it: {why}"),
    (
        "err.agent_stdio",
        "Cannot connect to the program's input and output",
    ),
    ("err.agent_test_ok", "Works · level C (chat only)"),
    ("default.group_name", "Group chat"),
    ("default.group_name_n", "Group chat ({n})"),
    (
        "tls.not_ready",
        "There is no root certificate yet. Turn on https first in Manage › System",
    ),
    ("tls.file_name", "AnyBot-root-certificate"),
    (
        "tls.profile_description",
        "Makes this device trust the certificate AnyBot issued",
    ),
    ("tls.profile_name", "AnyBot root certificate"),
    (
        "err.skill_path_absolute",
        "\"{path}\" in the skill must not be an absolute path. Nothing was kept",
    ),
    (
        "err.skill_path_outside",
        "\"{path}\" in the skill must not climb out of the skill folder (..). Nothing was kept",
    ),
    (
        "err.skill_path_hidden",
        "\"{path}\" in the skill must not be a hidden file. Nothing was kept",
    ),
    (
        "err.skill_path_secret",
        "\"{path}\" in the skill looks like a key file (.pem, .key, credentials). Nothing was kept",
    ),
    (
        "err.skill_path_symlink",
        "\"{path}\" in the skill must not be a symbolic link. Nothing was kept",
    ),
    (
        "err.skill_path_twice",
        "\"{path}\" in the skill appears twice. Nothing was kept",
    ),
    (
        "err.skill_too_big",
        "Skill too big: {files} files, {mb} MB (limit {max_files} files, {max_mb} MB)",
    ),
    ("err.skill_no_md", "There is no SKILL.md in here"),
    (
        "err.skill_bad_front",
        "The \"{field}\" at the top of SKILL.md is not right",
    ),
    (
        "err.skill_name_taken",
        "There is already a skill called \"{name}\"",
    ),
    (
        "err.skill_zip_bad",
        "That is not a zip file that can be read",
    ),
    (
        "err.skill_source_unknown",
        "Cannot tell what this is. Paste a GitHub folder address, owner/repo/path, or the address of a SKILL.md",
    ),
    (
        "err.skill_remote_failed",
        "Could not fetch the skill: {why}",
    ),
    (
        "err.skill_remote_internal",
        "Skills cannot be fetched from this machine or an internal network",
    ),
    (
        "err.skill_remote_missing",
        "Nothing there. Check the address",
    ),
    (
        "err.skill_remote_slow",
        "That took too long (over 20 seconds). Try again later",
    ),
    (
        "err.skill_github_limited",
        "GitHub is not letting us fetch for now. Try again later, or download the zip and upload it",
    ),
    (
        "err.skill_github_truncated",
        "This repo is too big for GitHub to list. Upload a zip instead",
    ),
    (
        "err.not_found_pending_skill",
        "This skill waiting to be installed is gone. Add it again",
    ),
    ("err.not_found_market_skill", "The market has no such skill"),
    ("err.flow_not_found", "Workflow not found"),
    ("err.flow_run_not_found", "Run not found"),
    ("err.flow_no_steps", "This workflow has no steps yet"),
    ("err.flow_already_running", "It is running already"),
    (
        "err.flow_queue_full",
        "The queue is full; this run was not taken",
    ),
    ("err.flow_run_wrong_state", "The run cannot do that now"),
    (
        "err.flow_cannot_try",
        "Only Bot, model and condition cards can be tried",
    ),
    ("err.flow_try_failed", "The try failed: {why}"),
    (
        "err.schedule_bad_span",
        "The calendar shows at most 62 days at a time",
    ),
    ("err.flow_bad_graph", "The workflow could not be read"),
    ("err.flow_no_trigger", "A workflow needs a trigger"),
    ("err.flow_two_triggers", "A workflow has only one trigger"),
    ("err.flow_trigger_stays", "The trigger cannot be removed"),
    ("err.flow_same_number", "Card number {id} is used twice"),
    ("err.flow_no_such_card", "There is no card {id}"),
    (
        "err.flow_line_to_itself",
        "Cannot connect: a card cannot lead to itself",
    ),
    (
        "err.flow_line_twice",
        "Cannot connect: the line is there already",
    ),
    (
        "err.flow_line_into_trigger",
        "Cannot connect: nothing leads into the trigger",
    ),
    (
        "err.flow_line_circle",
        "Cannot connect: it would close a circle",
    ),
    ("err.flow_port_not_check", "Only a condition has yes and no"),
    ("err.flow_rule_missing", "A scheduled trigger needs a time"),
    (
        "err.flow_rule_time",
        "Write the time as HH:MM, for example 09:00",
    ),
    (
        "err.flow_rule_date",
        "Write the date as YYYY-MM-DD, for example 2026-12-18",
    ),
    ("err.flow_rule_no_days", "Pick at least one day of the week"),
    (
        "err.flow_rule_day",
        "Pick a day from 1 to 31, or a weekday of the month",
    ),
    ("err.flow_rule_no_such_date", "That day does not exist"),
    (
        "err.flow_rule_too_often",
        "Every N minutes must be at least {n} minutes",
    ),
    ("err.flow_rule_every", "The interval must be 1 to {n}"),
    (
        "err.flow_rule_never",
        "That time has passed; it would never run",
    ),
    ("err.flow_not_scheduled", "This workflow is not a schedule"),
    (
        "err.flow_failed_twice",
        "{name} failed {n} times in a row and is paused. Last time: {why}",
    ),
    (
        "err.flow_watch_failed",
        "Paused: the page could not be read. {why}",
    ),
    (
        "err.flow_page_status",
        "This site refuses programs ({status})",
    ),
    ("err.flow_page_moved", "It moved to another site; use {url}"),
    ("err.flow_page_empty", "No text, or no browser to read it"),
    (
        "err.flow_page_unreachable",
        "Only public web pages can be read",
    ),
    ("err.push_flow_waiting", "Waiting for you: {prompt}"),
    ("err.push_flow_failed", "Failed at step {k}: {why}"),
    (
        "err.push_flow_refused",
        "Too many runs waiting; this one did not run",
    ),
    ("err.flow_check_no", "The condition does not hold: {why}"),
    ("err.flow_check_unclear", "Neither yes nor no: {words}"),
    ("err.flow_output_no_owner", "Choose a Bot to keep the file"),
    ("err.flow_stopped", "You stopped this run"),
    (
        "err.flow_interrupted",
        "AnyBot was closed during the run; it stopped here",
    ),
    ("err.flow_gone", "This workflow was deleted"),
    ("err.flow_engine_error", "The run went wrong: {why}"),
    ("err.flow_bot_gone", "This Bot is gone"),
    ("err.flow_bot_no_answer", "The Bot gave no answer"),
    (
        "err.flow_bot_unverified",
        "The Bot made changes in this step without passing verification",
    ),
    (
        "err.flow_bot_stopped",
        "The Bot stopped in this step: someone stopped it, or it waited too long for an answer (an approval, whether to go on)",
    ),
    ("err.flow_bot_failed", "The Bot failed this step: {why}"),
    ("err.flow_model_failed", "The model gave no answer: {why}"),
    ("flow.thread_title", "[Workflow] {name} step {k}"),
    ("flow.output_title", "[Workflow] {name}"),
    ("flow.schedule_title", "[Schedule] {name} {date}"),
    (
        "flow.schedule_step_title",
        "[Schedule] {name} {date} step {k}",
    ),
    (
        "err.flow_bad_name",
        "The name must be 1 to 60 characters on one line",
    ),
    (
        "err.flow_bad_reason",
        "That is not a reason to keep a version",
    ),
    ("err.workdir_exists", "That name already exists"),
    (
        "err.workdir_bad_name",
        "Name cannot be empty or contain slashes or control characters",
    ),
    (
        "err.workdir_op_failed",
        "Could not complete the file operation",
    ),
];
