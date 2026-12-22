//! Event kinds outside a turn: settings, Bots, groups, services, threads,
//! files, secrets, sign-in.

use super::super::Ty::{Any, Bool, Int, Obj, Str, Strs, Ts};
use super::super::{EventDef, f, null, opt};
use super::ev;

const BOT_FIELDS: super::super::Ty = Ts(
    "{ name: string; description: string; instructions: string; face: Record<string, unknown>; pinned: boolean; sort: number; group: number | null }",
);
const MODELS: super::super::Ty = Ts("{ provider_id: number; model: string; thinking: string }[]");

pub(super) const ADMIN: [EventDef; 59] = [
    ev(
        "setting.changed",
        "a setting changed",
        &[
            f("key", Str),
            f(
                "scope",
                Ts("\"system\" | \"default\" | \"bot\" | \"device\""),
            ),
            f("owner", Str),
            null("before", Any),
            null("after", Any),
        ],
    ),
    ev(
        "bot.created",
        "a Bot or group chat was made",
        &[f("bot_id", Int), f("name", Str), opt("kind", Str)],
    ),
    ev(
        "bot.changed",
        "a Bot's name, look or instructions changed",
        &[
            f("bot_id", Int),
            f("name", Str),
            f("fields", Strs),
            f("before", BOT_FIELDS),
            f("after", BOT_FIELDS),
        ],
    ),
    ev(
        "bot.deleted",
        "a Bot was deleted",
        &[f("bot_id", Int), f("name", Str)],
    ),
    ev(
        "bot.restored",
        "a deleted Bot came back",
        &[f("bot_id", Int), f("name", Str)],
    ),
    ev(
        "bot.models_changed",
        "a Bot's model list changed",
        &[
            f("bot_id", Int),
            f("count", Int),
            f("before", MODELS),
            f("after", MODELS),
        ],
    ),
    ev(
        "group.members_changed",
        "the members of a group chat changed",
        &[f("bot_id", Int), f("members", Ts("number[]"))],
    ),
    ev(
        "group.created",
        "a sidebar group was made",
        &[f("group_id", Int), f("name", Str)],
    ),
    ev(
        "group.renamed",
        "a sidebar group was renamed",
        &[f("group_id", Int), f("name", Str)],
    ),
    ev(
        "group.moved",
        "a sidebar group moved up or down",
        &[f("group_id", Int), f("move", Ts("\"up\" | \"down\""))],
    ),
    ev(
        "group.deleted",
        "a sidebar group was deleted",
        &[f("group_id", Int)],
    ),
    ev(
        "provider.added",
        "a model service was added",
        &[f("provider_id", Int), f("name", Str)],
    ),
    ev(
        "provider.changed",
        "a model service changed",
        &[f("provider_id", Int), f("name", Str)],
    ),
    ev(
        "provider.removed",
        "a model service was removed",
        &[f("provider_id", Int), f("name", Str)],
    ),
    ev(
        "provider.plan",
        "a service's plan or plan usage changed",
        &[f("provider_id", Int), opt("kind", Str)],
    ),
    ev(
        "thread.forked",
        "a thread was copied from another",
        &[f("from_thread", Int), f("from_seq", Int)],
    ),
    ev(
        "thread.renamed",
        "the person named a thread (null: back to automatic)",
        &[null("title", Str)],
    ),
    ev(
        "thread.titled",
        "a thread got its automatic title",
        &[f("title", Str)],
    ),
    ev("thread.archived", "a thread was archived", &[]),
    ev(
        "thread.restored",
        "a thread came back from the archive or was undeleted",
        &[],
    ),
    ev("thread.deleted", "a thread was deleted", &[]),
    ev(
        "file.viewed",
        "a device opened or downloaded a file",
        &[
            f("file_id", Str),
            f("name", Str),
            f("device", Str),
            f("dir", Str),
        ],
    ),
    ev(
        "workdir.deleted",
        "files or folders were deleted from a Bot's work folder",
        &[f("bot_id", Int), f("paths", Strs)],
    ),
    ev(
        "workdir.changed",
        "a folder was created, a file was uploaded, or an item was renamed in a Bot's work folder",
        &[
            f("bot_id", Int),
            f("action", Ts("\"mkdir\" | \"rename\" | \"upload\"")),
            f("path", Str),
            opt("from", Str),
        ],
    ),
    ev(
        "secret",
        "a secret was added, changed, deleted, shown or used",
        &[
            f(
                "action",
                Ts("\"add\" | \"update\" | \"delete\" | \"reveal\" | \"use\""),
            ),
            f("id", Int),
            f("name", Str),
            opt("detail", Obj),
            opt("purpose", Str),
            opt("approved_by", Str),
        ],
    ),
    ev(
        "browser.profile",
        "a browser profile was added or given to other Bots",
        &[
            f("action", Ts("\"create\" | \"assign\"")),
            f("id", Int),
            f("name", Str),
        ],
    ),
    ev(
        "auth.setup",
        "the password was set",
        &[f("device_id", Str), opt("ip", Str)],
    ),
    ev(
        "auth.login",
        "a device signed in",
        &[f("device_id", Str), f("name", Str), opt("ip", Str)],
    ),
    ev("auth.logout", "a device signed out", &[f("device_id", Str)]),
    ev(
        "device.revoked",
        "a device was signed out by another",
        &[f("device_id", Str), f("by", Str)],
    ),
    ev(
        "auth.password_reset",
        "the password was reset on the host",
        &[f("devices_logged_out", Int), f("where", Str)],
    ),
    ev(
        "auth.password_changed",
        "the password was changed from a device; the other devices were signed out",
        &[f("device_id", Str), f("devices_logged_out", Int)],
    ),
    ev("system.restart", "someone asked AnyBot to start again", &[]),
    ev(
        "system.disk_full",
        "the disk was full and the Bots were paused; written when writes worked again (since_ms: when it began)",
        &[f("since_ms", Int)],
    ),
    ev(
        "machine.changed",
        "a machine paired, went online or offline, was renamed or removed (id 0: a new one)",
        &[f("id", Int)],
    ),
    ev(
        "mcp.changed",
        "an MCP server was added, changed, switched on or off, given to other Bots or removed",
        &[f("id", Int)],
    ),
    ev(
        "backup.done",
        "a backup was made (FR-set-22, 23); `failed_dir` when the chosen folder could not be written and the data folder's backups/ was used instead",
        &[
            f("name", Str),
            f("bytes", Int),
            f("files", Int),
            f("ms", Int),
            f("auto", Bool),
            f("dir", Str),
            opt("failed_dir", Str),
            opt("why", Str),
        ],
    ),
    ev(
        "backup.failed",
        "a backup could not be made anywhere",
        &[f("dir", Str), f("why", Str), f("auto", Bool)],
    ),
    ev(
        "backup.restore",
        "a backup is ready to go back in; AnyBot restarts to swap it in (FR-set-24)",
        &[f("at_ms", Int), f("with_key", Bool)],
    ),
    ev(
        "import.done",
        "old data was imported (wiki 22 FR-mig-5, 8): the batch, its state (`done`, or `failed` when it was taken back because something went wrong) and how many of each",
        &[
            f("batch", Int),
            f("state", Str),
            f("counts", Obj),
            opt("why", Str),
        ],
    ),
    ev(
        "import.undone",
        "an import was taken back (FR-mig-7)",
        &[f("batch", Int), f("removed", Int)],
    ),
    ev(
        "update.checked",
        "the update source was asked for the latest release (FR-set-26): its version, date and what changed, or why it could not be asked",
        &[
            opt("latest", Str),
            opt("date", Str),
            opt("notes", Ts("Record<string, string>")),
            opt("error", Str),
            opt("detail", Str),
            f("auto", Bool),
        ],
    ),
    ev(
        "update.done",
        "AnyBot started as the new version after an update (FR-set-26)",
        &[f("from", Str), f("to", Str)],
    ),
    ev(
        "update.failed",
        "the new version could not start, so the version before came back with the backup made before the update",
        &[f("from", Str), f("to", Str), f("why", Str)],
    ),
    ev(
        "update.hands",
        "the person asked hands to update themselves to the host's version (FR-set-27)",
        &[f("ids", Ts("number[]"))],
    ),
    ev(
        "live.taken",
        "the person took the Bot's browser tab or a machine's screen into their own hands: the Bot waits",
        &[f("thread", Int), f("kind", Str), f("machine", Int)],
    ),
    ev(
        "live.given_back",
        "the person gave the Bot's browser tab or a machine's screen back to the Bot",
        &[f("thread", Int), f("kind", Str), f("machine", Int)],
    ),
    ev(
        "screen.input",
        "the person clicked, scrolled or typed on the screen of a machine (kept as a record: this is not judged by the gate)",
        &[f("machine", Int), f("input", Str)],
    ),
    ev(
        "memory.changed",
        "a memory note was written, deleted or brought back",
        &[f("note_id", Int)],
    ),
    ev(
        "memory.carried",
        "the memory found for a user message when it was sent (kept as it was)",
        &[
            f("seq", Int),
            opt("text", Str),
            opt("pieces", Ts("{ id: string; head: string; body: string }[]")),
            f(
                "items",
                Ts(
                    "{ note_id: number; title: string; chunk_id: number; heading: string; text: string; place: number; score: number; text_rank: number | null; coverage: number; via: string | null; pinned: boolean; recent: boolean; stale: boolean }[]",
                ),
            ),
        ],
    ),
    ev(
        "memory.noted",
        "the background tidying wrote notes, found a candidate rule or offered a learned skill after a conversation (shown in the chat as a margin note)",
        &[f(
            "items",
            Ts(
                "{ note_id: number; title: string; action: \"add\" | \"append\" | \"update\" | \"stale\" | \"rule\" | \"skill\"; version: number | null; before: number | null; text: string }[]",
            ),
        )],
    ),
    ev(
        "test",
        "a test event from the diagnostics page",
        &[f("text", Str)],
    ),
    ev(
        "flow.changed",
        "a workflow was made, saved, restored to a version or deleted",
        &[
            f("flow_id", Int),
            opt("name", Str),
            opt("deleted", Bool),
            opt("restored", Int),
            opt("touched", Ts("number[]")),
        ],
    ),
    ev(
        "page.changed",
        "an interactive page was made, updated, restored or deleted",
        &[
            f("page_id", Str),
            opt("title", Str),
            opt("version", Int),
            opt("deleted", Bool),
        ],
    ),
    ev(
        "flow.run",
        "a run of a workflow changed state; the first one of a run (no run_id) starts it, and its seq is the run's id",
        &[
            opt("run_id", Int),
            f("flow_id", Int),
            f(
                "state",
                Ts(
                    "\"queued\" | \"running\" | \"waiting\" | \"done\" | \"failed\" | \"stopped\" | \"interrupted\" | \"refused\"",
                ),
            ),
            opt("by", Str),
            opt("version_id", Int),
            opt("input", Str),
            opt("why", Str),
            opt("unchanged", Bool),
        ],
    ),
    ev(
        "flow.notice",
        "an output card told the person (a push notification with its words)",
        &[f("flow_id", Int), f("text", Str)],
    ),
    ev(
        "push.notice",
        "a system notification went out (push devices and the desktop shell show it; #250)",
        &[
            f("kind", Ts("\"done\" | \"ask\" | \"approve\"")),
            f("title", Str),
            f("body", Str),
            f("tag", Str),
            f("url", Str),
            opt("thread_id", Int),
        ],
    ),
    ev(
        "flow.schedule",
        "a scheduled workflow was paused (by the person, after failing twice in a row, or because its Bot is gone) or went on",
        &[f("flow_id", Int), f("paused", Bool), opt("why", Str)],
    ),
    ev(
        "flow.step",
        "a card of a workflow run changed state",
        &[
            f("run_id", Int),
            f("node", Int),
            f(
                "state",
                Ts(
                    "\"running\" | \"waiting\" | \"done\" | \"failed\" | \"skipped\" | \"stopped\" | \"interrupted\"",
                ),
            ),
            opt("output", Str),
            opt("files", Strs),
            opt("thread_id", Int),
            opt("port", Str),
            opt("why", Str),
        ],
    ),
];
