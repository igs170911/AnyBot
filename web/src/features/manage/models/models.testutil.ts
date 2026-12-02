import type { Provider } from "../../../lib/api";

/** A saved API service with a key, for the models tests. */
export const API_SVC: Provider = {
  id: 1,
  name: "Local LLM",
  protocol: "openai",
  base_url: "http://10.0.0.5:8080/v1",
  mode: "api",
  agent_kind: null,
  launch: null,
  test_state: null,
  test_message: null,
  level: null,
  command: null,
  login: null,
  locality: "lan",
  models: ["m-small", "m-big"],
  model_count: 2,
  last_test_ok: true,
  has_key: true,
  plan: null,
};

/** A saved external agent that passed its test. */
export const AGENT_SVC: Provider = {
  ...API_SVC,
  id: 2,
  name: "Claude Code",
  protocol: "acp",
  base_url: "",
  mode: "agent",
  agent_kind: "claude",
  test_state: "ok",
  level: "A",
  locality: "cloud",
  models: [],
  has_key: false,
  login: "claude login",
  plan: {
    rows: [
      {
        label: "week",
        used_percent: 30,
        resets_at_ms: null,
        reset_text: null,
        severity: "warning",
      },
    ],
    text: null,
    at_ms: Date.now(),
  },
};

export const USAGE = {
  plan: null,
  plan_supported: false,
  week: [{ model: "m-small", calls: 3, input: 1200, output: 40 }],
};

/** Routes every service panel needs, to spread into a fakeApi table. */
export const PANEL_ROUTES = {
  "GET /providers/:id/usage": USAGE,
  "GET /usage/prices": { prices: [] },
};
