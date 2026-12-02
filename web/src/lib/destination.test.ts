import { describe, expect, it } from "vitest";
import type { Provider } from "./api";
import { sendsTo } from "./destination";

const base = {
  name: "服務",
  base_url: "https://api.example.com/v1",
  mode: "api",
  locality: "cloud",
} as Provider;

describe("sendsTo", () => {
  // NFR-prov-8
  it("names_the_host_and_where_it_is", () => {
    expect(sendsTo(base)).toBe("對話會送到 api.example.com（雲端）");
    expect(
      sendsTo({
        ...base,
        base_url: "http://10.0.0.30:11434/v1",
        locality: "lan",
      }),
    ).toBe("對話會送到 10.0.0.30:11434（區網）");
  });
  it("says_the_cloud_for_an_external_agent", () => {
    expect(
      sendsTo({ ...base, mode: "agent", name: "Codex", base_url: "" }),
    ).toBe("對話會送到 Codex 的雲端服務");
  });
});
