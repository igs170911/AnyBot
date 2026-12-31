// Generated from crates/core/src/events/kinds.rs by `make gen-types`. Do not edit.

/** `chat.user` (v1): a message of the person; starts a task */
export type ChatUserBody = { text: string; attachments?: { id: string; name: string; bytes: number; image: boolean; mime: string; inbox?: string }[] | null; from_queue?: number | null; interjected?: boolean | null; asked_by?: { bot_id: number; name: string; thread_id: number; turn_id: number; chain: number[]; helper?: "look" | "work" } | null; canvas?: { id: number; name: string } | null; voice?: boolean | null };
/** `chat.imported` (v1): a message brought from the old version (wiki 22): who wrote it, its words, its own time and the tools a reply used, one line each */
export type ChatImportedBody = { role: "user" | "bot"; text: string; at: number; tools?: string[] | null };
/** `chat.notice` (v1): a line of the chat itself */
export type ChatNoticeBody = { text: string };
/** `chat.reaction` (v1): an emoji put on or taken off an answer (the person's) or a message of the person (the Bot's, actor bot) */
export type ChatReactionBody = { target_seq: number; emoji: string; on: boolean };
/** `interject.queued` (v1): a message waiting for the running turn */
export type InterjectQueuedBody = { text: string; now: boolean; attachments?: { id: string; name: string; bytes: number; image: boolean; mime: string; inbox?: string }[] | null; canvas?: { id: number; name: string } | null; voice?: boolean | null };
/** `interject.cancelled` (v1): a waiting message was taken back */
export type InterjectCancelledBody = { queue_seq: number; returned?: boolean | null };
/** `interject.promoted` (v1): a waiting message goes in now */
export type InterjectPromotedBody = { queue_seq: number };
/** `turn.started` (v1): a turn of the Bot begins */
export type TurnStartedBody = { provider_id?: number | null; model?: string | null; speaker?: number | null; regenerates?: number | null; nth?: number | null; total?: number | null };
/** `turn.ended` (v1): a turn ends: done, stopped, failed or interrupted */
export type TurnEndedBody = { reason: "done" | "stopped" | "failed" | "interrupted"; assessment?: "not_applicable" | "pending" | "verified" | "unverified" | "partial" | "blocked" | "failed" | null; open_effects?: number | null; usage: Record<string, unknown>; steps?: number | null; duration_ms?: number | null; provider_id?: number | null; model?: string | null; error_kind?: string | null; message?: string | null; resume?: { name: string; state: "maybe" | "not_run" }[] | null };
/** `turn.note` (v1): a note under the answer */
export type TurnNoteBody = { text: string };
/** `op.reconciled` (v1): a human reconciled an unfinished operation after crash/interruption (R-D) */
export type OpReconciledBody = { id: string; resolution: "observed" | "not_run"; note?: string | null };
/** `rule.hit` (v1): a rule about text matched (what it changed, or why it failed) */
export type RuleHitBody = { rule: number; phase: string; how: string; from?: string | null; to?: string | null; error?: string | null };
/** `text.delta` (v1): more text of the answer */
export type TextDeltaBody = { text: string };
/** `text.done` (v1): the whole text of the answer */
export type TextDoneBody = { text: string; interrupted: boolean; final?: string | null; speaker?: number | null; original?: string | null };
/** `step.prompt` (v2): what a step sends to the model (only what was added when it only grew; large messages as blob hashes) */
export type StepPromptBody = { step: number; model: string | null; provider_id: number | null; est_tokens: number; tools: string[]; messages: unknown[]; after?: { step: number; len: number } | null };
/** `step.model` (v1): what the model answered in a step */
export type StepModelBody = { step: number; text: string; calls: { id: string; name: string; args: unknown }[]; thinking?: { text: string; signature: string; model: string } | null };
/** `model.call` (v1): one call to a model: tokens, time, error */
export type ModelCallBody = { provider_id: number; model: string; input: number; output: number; cache_read: number; cache_write: number; duration_ms: number; error_kind: string | null; error_message: string | null; est_input?: number | null; context_used?: number | null; context_window?: number | null; purpose?: string | null };
/** `model.switched` (v1): the turn went on with a fallback model */
export type ModelSwitchedBody = { from: { provider_id: number; model: string; label: string }; to: { provider_id: number; model: string; label: string }; reason: string };
/** `tool.call` (v1): the model asked for a tool */
export type ToolCallBody = { id: string; name: string; args: unknown; kind?: string | null; step?: unknown | null; partial?: boolean | null };
/** `tool.started` (v1): a tool starts running */
export type ToolStartedBody = { id: string };
/** `tool.progress` (v1): output so far of a running command, or what the step shows while it runs */
export type ToolProgressBody = { id: string; text: string; detail?: unknown | null };
/** `tool.finished` (v1): a tool's result, as the model got it */
export type ToolFinishedBody = { id: string; name: string; outcome: "done" | "failed" | "denied" | "stopped" | "unknown"; text: string; duration_ms: number; detail?: unknown | null; cancelled?: boolean | null; truncated?: boolean | null; progress?: unknown | null; error_kind?: string | null };
/** `job.started` (v1): a command went on in the background */
export type JobStartedBody = { id: number; command: string; interactive?: boolean | null; machine?: number | null; hand_seq?: number | null };
/** `job.ended` (v1): a background command ended */
export type JobEndedBody = { id: number; command: string; exit: number; secs: number; by: string | null; started_seq: number | null; tail?: string | null; machine?: number | null; hand_seq?: number | null };
/** `loop.paused` (v1): the turn waits at a card: step limit, stuck, or a question to the person */
export type LoopPausedBody = { kind: "limit" | "stuck" | "ask"; steps?: number | null; limit?: number | null; reason?: string | null; summary?: string | null; tried?: string | null; why?: string | null; methods?: string[] | null; need?: string | null; id?: string | null; question?: string | null; choices?: string[] | null; deadline_ms?: number | null; show?: string | null };
/** `loop.resolved` (v1): the card was answered */
export type LoopResolvedBody = { kind: string; decision: string; id?: string | null };
/** `loop.auto` (v1): the card was answered by itself */
export type LoopAutoBody = { text: string };
/** `loop.hint` (v1): a reminder only the model sees */
export type LoopHintBody = { text: string; jobs?: unknown[] | null };
/** `work.notes` (v1): the Bot's own work notes, kept through a summary */
export type WorkNotesBody = { text: string };
/** `context.collapsed` (v1): long tool results before a point are folded */
export type ContextCollapsedBody = { before_seq: number };
/** `context.summary` (v1): everything before a point was summarised */
export type ContextSummaryBody = { text: string; keep_from_seq: number; recent_user: string[]; state: string | null; manual?: boolean | null; usage?: Record<string, unknown> | null };
/** `goal.verdict` (v1): the independent check of a goal or of /check: passed or not, and what is missing */
export type GoalVerdictBody = { scope: "goal" | "check"; passed: boolean; gaps: string[]; round: number; needs_person?: boolean | null; unclear?: boolean | null };
/** `mcp.app_call` (v1): the screen of an MCP App in the chat called a tool of its server (the person said yes when it changes things) */
export type McpAppCallBody = { server_id: number; server: string; tool: string; ok: boolean; confirmed: boolean; code?: string | null };
/** `mcp.app_context` (v1): the screen of an MCP App in the chat left context for the model; the newest per app goes with the next message */
export type McpAppContextBody = { server_id: number; server: string; tool: string; text: string };
/** `project.kept` (v1): the project of the conversation as it was when a turn started or ended: the snapshot, or why there is none */
export type ProjectKeptBody = { at: "start" | "end"; tree: string | null; why?: string | null; skipped?: string[] | null };
/** `project.restored` (v1): the person put files of the project back: how it was before and what it was made */
export type ProjectRestoredBody = { to_seq?: number | null; undoes?: number | null; before: string; after: string; count: number; files: string[] };
/** `review.started` (v1): the Bot starts to check what the conversation changed in its project; what an earlier check marked no longer counts */
export type ReviewStartedBody = Record<string, never>;
/** `review.mark` (v1): the check found something wrong at a line of the changes */
export type ReviewMarkBody = { path: string; gone: boolean; no: number; code: string; text: string };
/** `review.dropped` (v1): the person put away what the check marked */
export type ReviewDroppedBody = { mark: number };
/** `follow.set` (v1): the conversation comes back to its work by itself at a time: a look the Bot planned, or another try after the model service failed */
export type FollowSetBody = { why: "check" | "retry"; due_ms: number };
/** `follow.ended` (v1): that time is over: it came, or it is not wanted any more */
export type FollowEndedBody = { why: "check" | "retry"; by: "due" | "bot" | "user" };
/** `follow.gave_up` (v1): a turn failed and nothing more is tried by itself: the person is needed */
export type FollowGaveUpBody = { message: string };
/** `gate.decided` (v1): the permission gate let a call run or blocked it */
export type GateDecidedBody = { id: string; tool: string; mode: string; why: string; machine: string; results: unknown[]; result: string; by: string; risk?: string | null };
/** `gate.asked` (v1): the permission gate asks the person (approval card) */
export type GateAskedBody = { id: string; thread_id: number; tool: string; machine: string; mode: string; why: string; risk?: string | null; unreadable: string | null; rule: { id: number; category: string; action: string; target: string; note: string } | null; shown: string; actions: { category: string; action: string; target: string; text?: string; outcome: string }[]; drafts: { category: string; action: string; target: string; machine: string }[]; allow_always?: boolean | null; warning?: string | null; deadline_ms: number };
/** `gate.answered` (v1): the approval card was answered */
export type GateAnsweredBody = { id: string; choice: string };
/** `gate.rules_changed` (v1): a Bot's permission rules changed */
export type GateRulesChangedBody = Record<string, never>;
/** `gate.attachment_blocked` (v1): an attachment was refused by a rule */
export type GateAttachmentBlockedBody = { name: string; rule: string };
/** `setting.changed` (v1): a setting changed */
export type SettingChangedBody = { key: string; scope: "system" | "default" | "bot" | "device"; owner: string; before: unknown | null; after: unknown | null };
/** `bot.created` (v1): a Bot or group chat was made */
export type BotCreatedBody = { bot_id: number; name: string; kind?: string | null };
/** `bot.changed` (v1): a Bot's name, look or instructions changed */
export type BotChangedBody = { bot_id: number; name: string; fields: string[]; before: { name: string; description: string; instructions: string; face: Record<string, unknown>; pinned: boolean; sort: number; group: number | null }; after: { name: string; description: string; instructions: string; face: Record<string, unknown>; pinned: boolean; sort: number; group: number | null } };
/** `bot.deleted` (v1): a Bot was deleted */
export type BotDeletedBody = { bot_id: number; name: string };
/** `bot.restored` (v1): a deleted Bot came back */
export type BotRestoredBody = { bot_id: number; name: string };
/** `bot.models_changed` (v1): a Bot's model list changed */
export type BotModelsChangedBody = { bot_id: number; count: number; before: { provider_id: number; model: string; thinking: string }[]; after: { provider_id: number; model: string; thinking: string }[] };
/** `group.members_changed` (v1): the members of a group chat changed */
export type GroupMembersChangedBody = { bot_id: number; members: number[] };
/** `group.created` (v1): a sidebar group was made */
export type GroupCreatedBody = { group_id: number; name: string };
/** `group.renamed` (v1): a sidebar group was renamed */
export type GroupRenamedBody = { group_id: number; name: string };
/** `group.moved` (v1): a sidebar group moved up or down */
export type GroupMovedBody = { group_id: number; move: "up" | "down" };
/** `group.deleted` (v1): a sidebar group was deleted */
export type GroupDeletedBody = { group_id: number };
/** `provider.added` (v1): a model service was added */
export type ProviderAddedBody = { provider_id: number; name: string };
/** `provider.changed` (v1): a model service changed */
export type ProviderChangedBody = { provider_id: number; name: string };
/** `provider.removed` (v1): a model service was removed */
export type ProviderRemovedBody = { provider_id: number; name: string };
/** `provider.plan` (v1): a service's plan or plan usage changed */
export type ProviderPlanBody = { provider_id: number; kind?: string | null };
/** `thread.forked` (v1): a thread was copied from another */
export type ThreadForkedBody = { from_thread: number; from_seq: number };
/** `thread.planned` (v1): a thread was made with its words kept as a draft, to begin later */
export type ThreadPlannedBody = Record<string, never>;
/** `thread.renamed` (v1): the person named a thread (null: back to automatic) */
export type ThreadRenamedBody = { title: string | null };
/** `thread.titled` (v1): a thread got its automatic title */
export type ThreadTitledBody = { title: string };
/** `thread.archived` (v1): a thread was archived */
export type ThreadArchivedBody = Record<string, never>;
/** `thread.restored` (v1): a thread came back from the archive or was undeleted */
export type ThreadRestoredBody = Record<string, never>;
/** `thread.deleted` (v1): a thread was deleted */
export type ThreadDeletedBody = Record<string, never>;
/** `file.viewed` (v1): a device opened or downloaded a file */
export type FileViewedBody = { file_id: string; name: string; device: string; dir: string };
/** `workdir.deleted` (v1): files or folders were deleted from a Bot's work folder */
export type WorkdirDeletedBody = { bot_id: number; paths: string[] };
/** `workdir.changed` (v1): a folder was created, a file was uploaded, or an item was renamed in a Bot's work folder */
export type WorkdirChangedBody = { bot_id: number; action: "mkdir" | "rename" | "upload"; path: string; from?: string | null };
/** `secret` (v1): a secret was added, changed, deleted, shown or used */
export type SecretBody = { action: "add" | "update" | "delete" | "reveal" | "use"; id: number; name: string; detail?: Record<string, unknown> | null; purpose?: string | null; approved_by?: string | null };
/** `browser.profile` (v1): a browser profile was added or given to other Bots */
export type BrowserProfileBody = { action: "create" | "assign"; id: number; name: string };
/** `auth.setup` (v1): the password was set */
export type AuthSetupBody = { device_id: string; ip?: string | null };
/** `auth.login` (v1): a device signed in */
export type AuthLoginBody = { device_id: string; name: string; ip?: string | null };
/** `auth.logout` (v1): a device signed out */
export type AuthLogoutBody = { device_id: string };
/** `device.revoked` (v1): a device was signed out by another */
export type DeviceRevokedBody = { device_id: string; by: string };
/** `auth.password_reset` (v1): the password was reset on the host */
export type AuthPasswordResetBody = { devices_logged_out: number; where: string };
/** `auth.password_changed` (v1): the password was changed from a device; the other devices were signed out */
export type AuthPasswordChangedBody = { device_id: string; devices_logged_out: number };
/** `system.restart` (v1): someone asked AnyBot to start again */
export type SystemRestartBody = Record<string, never>;
/** `system.disk_full` (v1): the disk was full and the Bots were paused; written when writes worked again (since_ms: when it began) */
export type SystemDiskFullBody = { since_ms: number };
/** `machine.changed` (v1): a machine paired, went online or offline, was renamed or removed (id 0: a new one) */
export type MachineChangedBody = { id: number };
/** `mcp.changed` (v1): an MCP server was added, changed, switched on or off, given to other Bots or removed */
export type McpChangedBody = { id: number };
/** `backup.done` (v1): a backup was made (FR-set-22, 23); `failed_dir` when the chosen folder could not be written and the data folder's backups/ was used instead */
export type BackupDoneBody = { name: string; bytes: number; files: number; ms: number; auto: boolean; dir: string; failed_dir?: string | null; why?: string | null };
/** `backup.failed` (v1): a backup could not be made anywhere */
export type BackupFailedBody = { dir: string; why: string; auto: boolean };
/** `backup.restore` (v1): a backup is ready to go back in; AnyBot restarts to swap it in (FR-set-24) */
export type BackupRestoreBody = { at_ms: number; with_key: boolean };
/** `update.checked` (v1): the update source was asked for the latest release (FR-set-26): its version, date and what changed, or why it could not be asked */
export type UpdateCheckedBody = { latest?: string | null; date?: string | null; notes?: Record<string, string> | null; error?: string | null; detail?: string | null; auto: boolean };
/** `update.done` (v1): AnyBot started as the new version after an update (FR-set-26) */
export type UpdateDoneBody = { from: string; to: string };
/** `update.failed` (v1): the new version could not start, so the version before came back with the backup made before the update */
export type UpdateFailedBody = { from: string; to: string; why: string };
/** `update.hands` (v1): the person asked hands to update themselves to the host's version (FR-set-27) */
export type UpdateHandsBody = { ids: number[] };
/** `live.taken` (v1): the person took the Bot's browser tab or a machine's screen into their own hands: the Bot waits */
export type LiveTakenBody = { thread: number; kind: string; machine: number };
/** `live.given_back` (v1): the person gave the Bot's browser tab or a machine's screen back to the Bot */
export type LiveGivenBackBody = { thread: number; kind: string; machine: number };
/** `screen.input` (v1): the person clicked, scrolled or typed on the screen of a machine (kept as a record: this is not judged by the gate) */
export type ScreenInputBody = { machine: number; input: string };
/** `memory.changed` (v1): a memory note was written, deleted or brought back */
export type MemoryChangedBody = { note_id: number };
/** `memory.carried` (v1): the memory found for a user message when it was sent (kept as it was) */
export type MemoryCarriedBody = { seq: number; text?: string | null; pieces?: { id: string; head: string; body: string }[] | null; items: { note_id: number; title: string; chunk_id: number; heading: string; text: string; place: number; score: number; text_rank: number | null; coverage: number; via: string | null; pinned: boolean; recent: boolean; stale: boolean }[] };
/** `memory.noted` (v1): the background tidying wrote notes, found a candidate rule or offered a learned skill after a conversation (shown in the chat as a margin note) */
export type MemoryNotedBody = { items: { note_id: number; title: string; action: "add" | "append" | "update" | "stale" | "rule" | "skill" | "skill_propose"; version: number | null; before: number | null; text: string }[] };
/** `test` (v1): a test event from the diagnostics page */
export type TestBody = { text: string };
/** `flow.changed` (v1): a workflow was made, saved, restored to a version or deleted */
export type FlowChangedBody = { flow_id: number; name?: string | null; deleted?: boolean | null; restored?: number | null; touched?: number[] | null };
/** `page.changed` (v1): an interactive page was made, updated, restored or deleted */
export type PageChangedBody = { page_id: string; title?: string | null; version?: number | null; deleted?: boolean | null };
/** `flow.run` (v1): a run of a workflow changed state; the first one of a run (no run_id) starts it, and its seq is the run's id */
export type FlowRunBody = { run_id?: number | null; flow_id: number; state: "queued" | "running" | "waiting" | "done" | "failed" | "stopped" | "interrupted" | "refused"; by?: string | null; version_id?: number | null; input?: string | null; why?: string | null; unchanged?: boolean | null };
/** `flow.notice` (v1): an output card told the person (a push notification with its words) */
export type FlowNoticeBody = { flow_id: number; text: string };
/** `push.notice` (v1): a system notification went out (push devices and the desktop shell show it; #250) */
export type PushNoticeBody = { kind: "done" | "ask" | "approve"; title: string; body: string; tag: string; url: string; thread_id?: number | null };
/** `flow.schedule` (v1): a scheduled workflow was paused (by the person, after failing twice in a row, or because its Bot is gone) or went on */
export type FlowScheduleBody = { flow_id: number; paused: boolean; why?: string | null };
/** `flow.repair` (v1): a Bot was asked to find out why a run of a workflow failed and to repair it, in a conversation of its own */
export type FlowRepairBody = { flow_id: number; run_id: number; thread_id: number };
/** `flow.step` (v1): a card of a workflow run changed state */
export type FlowStepBody = { run_id: number; node: number; state: "running" | "waiting" | "done" | "failed" | "skipped" | "stopped" | "interrupted"; output?: string | null; files?: string[] | null; thread_id?: number | null; port?: string | null; why?: string | null };

/** The body of each kind of event. */
export type EventBodies = {
  "chat.user": ChatUserBody;
  "chat.imported": ChatImportedBody;
  "chat.notice": ChatNoticeBody;
  "chat.reaction": ChatReactionBody;
  "interject.queued": InterjectQueuedBody;
  "interject.cancelled": InterjectCancelledBody;
  "interject.promoted": InterjectPromotedBody;
  "turn.started": TurnStartedBody;
  "turn.ended": TurnEndedBody;
  "turn.note": TurnNoteBody;
  "op.reconciled": OpReconciledBody;
  "rule.hit": RuleHitBody;
  "text.delta": TextDeltaBody;
  "text.done": TextDoneBody;
  "step.prompt": StepPromptBody;
  "step.model": StepModelBody;
  "model.call": ModelCallBody;
  "model.switched": ModelSwitchedBody;
  "tool.call": ToolCallBody;
  "tool.started": ToolStartedBody;
  "tool.progress": ToolProgressBody;
  "tool.finished": ToolFinishedBody;
  "job.started": JobStartedBody;
  "job.ended": JobEndedBody;
  "loop.paused": LoopPausedBody;
  "loop.resolved": LoopResolvedBody;
  "loop.auto": LoopAutoBody;
  "loop.hint": LoopHintBody;
  "work.notes": WorkNotesBody;
  "context.collapsed": ContextCollapsedBody;
  "context.summary": ContextSummaryBody;
  "goal.verdict": GoalVerdictBody;
  "mcp.app_call": McpAppCallBody;
  "mcp.app_context": McpAppContextBody;
  "project.kept": ProjectKeptBody;
  "project.restored": ProjectRestoredBody;
  "review.started": ReviewStartedBody;
  "review.mark": ReviewMarkBody;
  "review.dropped": ReviewDroppedBody;
  "follow.set": FollowSetBody;
  "follow.ended": FollowEndedBody;
  "follow.gave_up": FollowGaveUpBody;
  "gate.decided": GateDecidedBody;
  "gate.asked": GateAskedBody;
  "gate.answered": GateAnsweredBody;
  "gate.rules_changed": GateRulesChangedBody;
  "gate.attachment_blocked": GateAttachmentBlockedBody;
  "setting.changed": SettingChangedBody;
  "bot.created": BotCreatedBody;
  "bot.changed": BotChangedBody;
  "bot.deleted": BotDeletedBody;
  "bot.restored": BotRestoredBody;
  "bot.models_changed": BotModelsChangedBody;
  "group.members_changed": GroupMembersChangedBody;
  "group.created": GroupCreatedBody;
  "group.renamed": GroupRenamedBody;
  "group.moved": GroupMovedBody;
  "group.deleted": GroupDeletedBody;
  "provider.added": ProviderAddedBody;
  "provider.changed": ProviderChangedBody;
  "provider.removed": ProviderRemovedBody;
  "provider.plan": ProviderPlanBody;
  "thread.forked": ThreadForkedBody;
  "thread.planned": ThreadPlannedBody;
  "thread.renamed": ThreadRenamedBody;
  "thread.titled": ThreadTitledBody;
  "thread.archived": ThreadArchivedBody;
  "thread.restored": ThreadRestoredBody;
  "thread.deleted": ThreadDeletedBody;
  "file.viewed": FileViewedBody;
  "workdir.deleted": WorkdirDeletedBody;
  "workdir.changed": WorkdirChangedBody;
  "secret": SecretBody;
  "browser.profile": BrowserProfileBody;
  "auth.setup": AuthSetupBody;
  "auth.login": AuthLoginBody;
  "auth.logout": AuthLogoutBody;
  "device.revoked": DeviceRevokedBody;
  "auth.password_reset": AuthPasswordResetBody;
  "auth.password_changed": AuthPasswordChangedBody;
  "system.restart": SystemRestartBody;
  "system.disk_full": SystemDiskFullBody;
  "machine.changed": MachineChangedBody;
  "mcp.changed": McpChangedBody;
  "backup.done": BackupDoneBody;
  "backup.failed": BackupFailedBody;
  "backup.restore": BackupRestoreBody;
  "update.checked": UpdateCheckedBody;
  "update.done": UpdateDoneBody;
  "update.failed": UpdateFailedBody;
  "update.hands": UpdateHandsBody;
  "live.taken": LiveTakenBody;
  "live.given_back": LiveGivenBackBody;
  "screen.input": ScreenInputBody;
  "memory.changed": MemoryChangedBody;
  "memory.carried": MemoryCarriedBody;
  "memory.noted": MemoryNotedBody;
  "test": TestBody;
  "flow.changed": FlowChangedBody;
  "page.changed": PageChangedBody;
  "flow.run": FlowRunBody;
  "flow.notice": FlowNoticeBody;
  "push.notice": PushNoticeBody;
  "flow.schedule": FlowScheduleBody;
  "flow.repair": FlowRepairBody;
  "flow.step": FlowStepBody;
};

export type EventKind = keyof EventBodies;

/** Format version of each kind (the `v` of its events). */
export const EVENT_VERSIONS: Record<EventKind, number> = {
  "chat.user": 1,
  "chat.imported": 1,
  "chat.notice": 1,
  "chat.reaction": 1,
  "interject.queued": 1,
  "interject.cancelled": 1,
  "interject.promoted": 1,
  "turn.started": 1,
  "turn.ended": 1,
  "turn.note": 1,
  "op.reconciled": 1,
  "rule.hit": 1,
  "text.delta": 1,
  "text.done": 1,
  "step.prompt": 2,
  "step.model": 1,
  "model.call": 1,
  "model.switched": 1,
  "tool.call": 1,
  "tool.started": 1,
  "tool.progress": 1,
  "tool.finished": 1,
  "job.started": 1,
  "job.ended": 1,
  "loop.paused": 1,
  "loop.resolved": 1,
  "loop.auto": 1,
  "loop.hint": 1,
  "work.notes": 1,
  "context.collapsed": 1,
  "context.summary": 1,
  "goal.verdict": 1,
  "mcp.app_call": 1,
  "mcp.app_context": 1,
  "project.kept": 1,
  "project.restored": 1,
  "review.started": 1,
  "review.mark": 1,
  "review.dropped": 1,
  "follow.set": 1,
  "follow.ended": 1,
  "follow.gave_up": 1,
  "gate.decided": 1,
  "gate.asked": 1,
  "gate.answered": 1,
  "gate.rules_changed": 1,
  "gate.attachment_blocked": 1,
  "setting.changed": 1,
  "bot.created": 1,
  "bot.changed": 1,
  "bot.deleted": 1,
  "bot.restored": 1,
  "bot.models_changed": 1,
  "group.members_changed": 1,
  "group.created": 1,
  "group.renamed": 1,
  "group.moved": 1,
  "group.deleted": 1,
  "provider.added": 1,
  "provider.changed": 1,
  "provider.removed": 1,
  "provider.plan": 1,
  "thread.forked": 1,
  "thread.planned": 1,
  "thread.renamed": 1,
  "thread.titled": 1,
  "thread.archived": 1,
  "thread.restored": 1,
  "thread.deleted": 1,
  "file.viewed": 1,
  "workdir.deleted": 1,
  "workdir.changed": 1,
  "secret": 1,
  "browser.profile": 1,
  "auth.setup": 1,
  "auth.login": 1,
  "auth.logout": 1,
  "device.revoked": 1,
  "auth.password_reset": 1,
  "auth.password_changed": 1,
  "system.restart": 1,
  "system.disk_full": 1,
  "machine.changed": 1,
  "mcp.changed": 1,
  "backup.done": 1,
  "backup.failed": 1,
  "backup.restore": 1,
  "update.checked": 1,
  "update.done": 1,
  "update.failed": 1,
  "update.hands": 1,
  "live.taken": 1,
  "live.given_back": 1,
  "screen.input": 1,
  "memory.changed": 1,
  "memory.carried": 1,
  "memory.noted": 1,
  "test": 1,
  "flow.changed": 1,
  "page.changed": 1,
  "flow.run": 1,
  "flow.notice": 1,
  "push.notice": 1,
  "flow.schedule": 1,
  "flow.repair": 1,
  "flow.step": 1,
};
