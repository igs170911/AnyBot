import { describe, expect, it } from "vitest";
import { runCases } from "./cases.testutil";
import { flowRunsApi } from "./flowRuns";
import { flowsApi, fullGraph } from "./flows";
import { flowWatchApi } from "./flowWatch";

const g = {
  nodes: [{ id: 1, x: 0, y: 0, type: "trigger" as const }],
  edges: [],
  notes: [],
};
const flow = { id: 3, name: "晨報", graph: g, created_ms: 1, updated_ms: 2 };

runCases("flow_requests", [
  {
    name: "flows",
    call: () => flowsApi.flows(),
    route: "GET /flows",
    reply: { flows: [flow] },
    result: [flow],
  },
  {
    name: "flow",
    call: () => flowsApi.flow(3),
    route: "GET /flows/:id",
    reply: flow,
    result: flow,
  },
  {
    name: "createFlow",
    call: () => flowsApi.createFlow("晨報"),
    route: "POST /flows",
    body: { name: "晨報" },
    reply: flow,
    result: flow,
  },
  {
    name: "saveFlow",
    call: () => flowsApi.saveFlow(3, "晨報", g),
    route: "PUT /flows/:id",
    body: { name: "晨報", graph: g },
    reply: flow,
    result: flow,
  },
  {
    name: "deleteFlow",
    call: () => flowsApi.deleteFlow(3),
    route: "DELETE /flows/:id",
  },
  {
    name: "restoreFlow",
    call: () => flowsApi.restoreFlow(3),
    route: "POST /flows/:id/restore",
    body: {},
    reply: flow,
    result: flow,
  },
  {
    name: "flowVersions",
    call: () => flowsApi.flowVersions(3),
    route: "GET /flows/:id/versions",
    reply: { versions: [{ id: 1 }] },
    result: [{ id: 1 }],
  },
  {
    name: "keepFlowVersion",
    call: () => flowsApi.keepFlowVersion(3, "idle"),
    route: "POST /flows/:id/versions",
    body: { reason: "idle" },
  },
  {
    name: "restoreFlowVersion",
    call: () => flowsApi.restoreFlowVersion(3, 9),
    route: "POST /flows/:id/versions/:v/restore",
    body: {},
    reply: flow,
    result: flow,
  },
  {
    name: "runFlow",
    call: () => flowRunsApi.runFlow(3),
    route: "POST /flows/:id/run",
    body: {},
  },
  {
    name: "flowRuns",
    call: () => flowRunsApi.flowRuns(3, 50),
    route: "GET /flows/:id/runs",
    search: "?limit=20&before=50",
    reply: { runs: [] },
    result: [],
  },
  {
    name: "stopRun",
    call: () => flowRunsApi.stopRun(7),
    route: "POST /flow-runs/:run/stop",
    body: {},
  },
  {
    name: "continueRun",
    call: () => flowRunsApi.continueRun(7),
    route: "POST /flow-runs/:run/continue",
    body: {},
  },
  {
    name: "resumeRun",
    call: () => flowRunsApi.resumeRun(7),
    route: "POST /flow-runs/:run/resume",
    body: {},
  },
  {
    name: "tryCard",
    call: () => flowRunsApi.tryCard(3, 2),
    route: "POST /flows/:id/nodes/:node/try",
    body: {},
  },
  {
    name: "last look at a watched page",
    call: () => flowWatchApi.last(3),
    route: "GET /flows/:id/watch",
  },
  {
    name: "look at a page now",
    call: () => flowWatchApi.look({ url: "shop.example", words: "NT$" }),
    route: "POST /flows/watch/look",
    body: { url: "shop.example", words: "NT$" },
  },
]);

describe("fullGraph", () => {
  it("fills in what the server leaves out of a note", () => {
    const got = fullGraph({
      nodes: [],
      notes: [{ id: 4, kind: "sticky" } as never],
    });
    expect(got.edges).toEqual([]);
    expect(got.notes[0]).toMatchObject({
      text: "",
      color: "",
      points: [],
      w: 0,
    });
    expect(fullGraph(null)).toEqual({ nodes: [], edges: [], notes: [] });
  });
});
