import type { Provider } from "../lib/api";

/** A saved service for tests; override what the test cares about. */
export function provider(over: Partial<Provider> = {}): Provider {
  return {
    id: 1,
    name: "OpenAI",
    protocol: "openai",
    base_url: "https://api.openai.com/v1",
    mode: "api",
    agent_kind: null,
    launch: null,
    test_state: null,
    test_message: null,
    level: null,
    command: null,
    login: null,
    locality: "cloud",
    models: ["gpt-a", "gpt-b"],
    model_count: 2,
    last_test_ok: true,
    has_key: true,
    plan: null,
    ...over,
  };
}
