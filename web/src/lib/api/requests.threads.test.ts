import { api } from "../api";
import { runCases } from "./cases.testutil";

runCases("thread_requests", [
  {
    name: "threadById",
    call: () => api.threadById(8),
    route: "GET /threads/:id",
  },
  { name: "thread", call: () => api.thread(8), route: "GET /bots/:id/thread" },
  {
    name: "stepPrompt",
    call: () => api.stepPrompt(8, 3),
    route: "GET /threads/:id/steps/:seq/prompt",
  },
  {
    name: "messages",
    call: () => api.messages(8),
    route: "GET /threads/:id/messages",
    search: "",
  },
  {
    name: "messages_before",
    call: () => api.messages(8, 20),
    route: "GET /threads/:id/messages",
    search: "?before=20",
  },
  {
    name: "sendMessage",
    call: () => api.sendMessage(8, "c", "yo", "now", ["a1"]),
    route: "POST /threads/:id/messages",
    body: { client_id: "c", text: "yo", mode: "now", attachments: ["a1"] },
  },
  {
    name: "sendMessage_default_attachments",
    call: () => api.sendMessage(8, "c", "yo", "queue"),
    route: "POST /threads/:id/messages",
    body: { client_id: "c", text: "yo", mode: "queue", attachments: [] },
  },
  {
    // FR-wf-22
    name: "sendMessage_beside_the_canvas",
    call: () => api.sendMessage(8, "c", "這個", "queue", [], 3),
    route: "POST /threads/:id/messages",
    body: {
      client_id: "c",
      text: "這個",
      mode: "queue",
      attachments: [],
      canvas: 3,
    },
  },
  {
    name: "threads",
    call: () => api.threads(1, false, null, 20),
    route: "GET /bots/:id/threads",
    search: "?archived=false&limit=20",
  },
  {
    name: "threads_before",
    call: () => api.threads(1, true, "zz", 5),
    route: "GET /bots/:id/threads",
    search: "?archived=true&limit=5&before=zz",
  },
  {
    name: "createThread",
    call: () => api.createThread(1),
    route: "POST /bots/:id/threads",
    body: {},
  },
  {
    name: "updateThread",
    call: () => api.updateThread(6, { title: "T" }),
    route: "PUT /threads/:id",
    body: { title: "T" },
  },
  {
    name: "deleteThread",
    call: () => api.deleteThread(6),
    route: "DELETE /threads/:id",
  },
  {
    name: "undeleteThread",
    call: () => api.undeleteThread(6),
    route: "POST /threads/:id/restore",
  },
  {
    name: "forkThread",
    call: () => api.forkThread(6, 4),
    route: "POST /threads/:id/fork",
    body: { seq: 4 },
  },
  {
    name: "draft",
    call: () => api.draft(6),
    route: "GET /threads/:id/draft",
    reply: { text: "d" },
    result: "d",
  },
  {
    name: "saveDraft",
    call: () => api.saveDraft(6, "d"),
    route: "PUT /threads/:id/draft",
    body: { text: "d" },
  },
  {
    name: "viewed",
    call: () => api.viewed(6),
    route: "POST /threads/:id/viewed",
    body: {},
  },
  {
    name: "react",
    call: () => api.react(6, 2, "+1", true),
    route: "POST /threads/:id/reactions",
    body: { seq: 2, emoji: "+1", on: true },
  },
  {
    name: "markRead",
    call: () => api.markRead(6, 7),
    route: "POST /threads/:id/read",
    body: { seq: 7 },
  },
  {
    name: "search_all",
    call: () => api.search("a&b"),
    route: "GET /search",
    search: "?q=a%26b",
    reply: { results: [1] },
    result: [1],
  },
  {
    name: "search_bot",
    call: () => api.search("x", 3),
    route: "GET /search",
    search: "?q=x&bot=3",
    reply: { results: [] },
    result: [],
  },
  {
    name: "stopThread",
    call: () => api.stopThread(6),
    route: "POST /threads/:id/stop",
  },
  {
    name: "regenerate",
    call: () => api.regenerate(6),
    route: "POST /threads/:id/regenerate",
    search: "",
  },
  {
    name: "regenerate_fallback",
    call: () => api.regenerate(6, true),
    route: "POST /threads/:id/regenerate",
    search: "?fallback=true",
  },
  {
    name: "resend",
    call: () => api.resend(6),
    route: "POST /threads/:id/resend",
    search: "",
  },
  {
    name: "resend_fallback",
    call: () => api.resend(6, true),
    route: "POST /threads/:id/resend",
    search: "?fallback=true",
  },
  {
    name: "cancelQueued",
    call: () => api.cancelQueued(6, 3),
    route: "POST /threads/:id/queue/:seq/cancel",
  },
  {
    name: "promoteQueued",
    call: () => api.promoteQueued(6, 3),
    route: "POST /threads/:id/queue/:seq/now",
  },
]);
