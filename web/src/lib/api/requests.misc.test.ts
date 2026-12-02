import { describe, expect, it } from "vitest";
import { activityApi, fileUrl, queryString, workdirUrl } from "../activityApi";
import { facePresetsApi } from "../facePresetsApi";
import { gateApi } from "../gateApi";
import { loopApi } from "../loopApi";
import { pushApi } from "../pushApi";
import { secretsApi } from "../secretsApi";
import { runCases } from "./cases.testutil";

const face = { shape: 1 } as never;

runCases("activity_gate_loop_push_secret_requests", [
  {
    name: "tasks",
    call: () => activityApi.tasks({ bot: 1, status: "", q: "x" }),
    route: "GET /tasks",
    search: "?bot=1&q=x",
  },
  {
    name: "taskCounts",
    call: () => activityApi.taskCounts(),
    route: "GET /tasks/counts",
  },
  { name: "task", call: () => activityApi.task(4), route: "GET /tasks/:id" },
  {
    name: "usage_activity",
    call: () => activityApi.usage(1, 2, -480),
    route: "GET /usage",
    search: "?from=1&to=2&tz=-480",
  },
  {
    name: "prices",
    call: () => activityApi.prices(),
    route: "GET /usage/prices",
    reply: { prices: [1] },
    result: [1],
  },
  {
    name: "setPrice",
    call: () => activityApi.setPrice(2, 1.5, null),
    route: "PUT /usage/prices/:id",
    body: { price_in: 1.5, price_out: null },
  },
  {
    name: "files",
    call: () => activityApi.files({ kind: "doc", after: null }),
    route: "GET /files",
    search: "?kind=doc",
  },
  { name: "file", call: () => activityApi.file("f1"), route: "GET /files/:id" },
  {
    name: "filesUsage",
    call: () => activityApi.filesUsage(),
    route: "GET /files/usage",
  },
  {
    name: "workdir",
    call: () => activityApi.workdir(2, "src"),
    route: "GET /workdir",
    search: "?bot=2&path=src&machine=host",
  },
  {
    name: "gate_open",
    call: () => gateApi.open(),
    route: "GET /gate/open",
    reply: { bots: [{ id: 1, name: "a" }] },
    result: [{ id: 1, name: "a" }],
  },
  {
    name: "gate_rules",
    call: () => gateApi.rules(2),
    route: "GET /gate/rules",
    search: "?bot=2",
  },
  {
    name: "gate_add",
    call: () => gateApi.add(2, { category: "c" } as never),
    route: "POST /gate/rules",
    search: "?bot=2",
    body: { category: "c" },
  },
  {
    name: "gate_update",
    call: () => gateApi.update(5, { category: "c" } as never),
    route: "PUT /gate/rules/:id",
    body: { category: "c" },
  },
  {
    name: "gate_remove",
    call: () => gateApi.remove(5),
    route: "DELETE /gate/rules/:id",
  },
  {
    name: "gate_try",
    call: () => gateApi.tryIt(2, "cmd", "run", "ls"),
    route: "POST /gate/try",
    body: { bot: 2, category: "cmd", action: "run", text: "ls" },
  },
  {
    name: "gate_answer",
    call: () => gateApi.answer(1, 2, "c", "allow_once", []),
    route: "POST /gate/answer",
    body: {
      thread_id: 1,
      turn_id: 2,
      call_id: "c",
      choice: "allow_once",
      rules: [],
    },
  },
  {
    name: "loop_decide",
    call: () => loopApi.decide(4, { decision: "method", index: 1 }),
    route: "POST /threads/:id/decide",
    body: { decision: "method", index: 1 },
  },
  {
    name: "loop_resume",
    call: () => loopApi.resume(4),
    route: "POST /threads/:id/resume",
    body: {},
  },
  {
    name: "loop_summarize",
    call: () => loopApi.summarize(4),
    route: "POST /threads/:id/summarize",
    body: {},
  },
  {
    name: "loop_context",
    call: () => loopApi.context(4, "a b"),
    route: "GET /threads/:id/context",
    search: "?r=a%20b",
  },
  { name: "push_key", call: () => pushApi.key(), route: "GET /push/key" },
  {
    name: "push_status",
    call: () => pushApi.status(),
    route: "GET /push/subscription",
  },
  {
    name: "push_subscribe",
    call: () =>
      pushApi.subscribe({ endpoint: "e", keys: { p256dh: "p", auth: "a" } }),
    route: "PUT /push/subscription",
    body: { endpoint: "e", keys: { p256dh: "p", auth: "a" } },
  },
  {
    name: "push_unsubscribe",
    call: () => pushApi.unsubscribe(),
    route: "DELETE /push/subscription",
  },
  {
    name: "push_kinds",
    call: () => pushApi.setKinds({ done: true, ask: false, approve: true }),
    route: "PUT /push/kinds",
    body: { done: true, ask: false, approve: true },
  },
  { name: "push_test", call: () => pushApi.test(), route: "POST /push/test" },
  {
    name: "push_presence",
    call: () => pushApi.presence(null),
    route: "PUT /push/presence",
    body: { thread_id: null },
  },
  {
    name: "presets_list",
    call: () => facePresetsApi.list(),
    route: "GET /face-presets",
    reply: { presets: [1] },
    result: [1],
  },
  {
    name: "presets_create",
    call: () => facePresetsApi.create("n", face),
    route: "POST /face-presets",
    body: { name: "n", face },
  },
  {
    name: "presets_remove",
    call: () => facePresetsApi.remove(3),
    route: "DELETE /face-presets/:id",
  },
  {
    name: "secrets_list",
    call: () => secretsApi.list(),
    route: "GET /secrets",
  },
  {
    name: "secrets_add",
    call: () =>
      secretsApi.add({ kind: "login", name: "n", hint: "", bots: [] }),
    route: "POST /secrets",
    body: { kind: "login", name: "n", hint: "", bots: [] },
  },
  {
    name: "secrets_change",
    call: () => secretsApi.change(3, { name: "m" }),
    route: "PUT /secrets/:id",
    body: { name: "m" },
  },
  {
    name: "secrets_remove",
    call: () => secretsApi.remove(3),
    route: "DELETE /secrets/:id",
  },
  {
    name: "secrets_reveal",
    call: () => secretsApi.reveal(3, "pw"),
    route: "POST /secrets/:id/reveal",
    body: { password: "pw" },
  },
  {
    name: "secrets_import",
    call: () => secretsApi.importCsv("a,b", false),
    route: "POST /secrets/import",
    body: { csv: "a,b", commit: false },
  },
  {
    name: "secrets_words",
    call: () => secretsApi.recoveryWords(),
    route: "POST /secrets/recovery/show",
    body: { password: "" },
    reply: { words: ["w"] },
    result: ["w"],
  },
  {
    name: "secrets_ack",
    call: () => secretsApi.ackRecovery(),
    route: "POST /secrets/recovery/acknowledge",
    body: {},
  },
  {
    name: "secrets_restore",
    call: () => secretsApi.restoreRecovery("w1 w2"),
    route: "POST /secrets/recovery/restore",
    body: { words: "w1 w2" },
  },
]);

describe("url_helpers", () => {
  it("queryString_skips_empty_values", () => {
    expect(queryString({ a: 1, b: "", c: null, d: undefined, e: "x y" })).toBe(
      "?a=1&e=x+y",
    );
    expect(queryString({})).toBe("");
  });
  it("fileUrl_picks_the_flag", () => {
    expect(fileUrl("f", "thumb")).toBe("/api/files/f/content");
    expect(fileUrl("f", "view")).toBe("/api/files/f/content?view=1");
    expect(fileUrl("f", "download")).toBe("/api/files/f/content?download=1");
  });
  it("workdirUrl_marks_downloads", () => {
    expect(workdirUrl(1, "a/b")).toBe("/api/workdir/file?bot=1&path=a%2Fb");
    expect(workdirUrl(1, "a", true)).toBe(
      "/api/workdir/file?bot=1&path=a&download=1",
    );
  });
});
