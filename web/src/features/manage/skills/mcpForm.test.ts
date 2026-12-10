import { describe, expect, it } from "vitest";
import { shortName } from "./McpTools";
import { server } from "./mcp.testutil";
import {
  type Draft,
  failText,
  inputOf,
  newPair,
  pairsOf,
  problem,
  resolvePairs,
  secretIds,
  splitArgs,
  startDraft,
} from "./mcpForm";

const draft = (over: Partial<Draft> = {}): Draft => ({
  ...startDraft(null),
  name: "git",
  command: "npx",
  ...over,
});

describe("mcpForm", () => {
  it("splits_arguments_one_per_line_and_drops_blank_lines", () => {
    expect(splitArgs(" -y \n\n pkg@1 \n")).toEqual(["-y", "pkg@1"]);
  });

  it("reads_a_stored_table_with_a_secret_as_a_kept_reference", () => {
    const rows = pairsOf({ A: "x", B: { secret: 4 } });
    expect(rows[0]).toMatchObject({ key: "A", value: "x", secret: false });
    expect(rows[1]).toMatchObject({
      key: "B",
      value: "",
      secret: true,
      ref: 4,
    });
    expect(secretIds({ A: "x", B: { secret: 4 } })).toEqual([4]);
  });

  it("says_what_is_missing_for_each_way_to_connect", () => {
    expect(problem(draft())).toBe("");
    expect(problem(draft({ name: "bad name" }))).toBe("name");
    expect(problem(draft({ command: " " }))).toBe("command");
    expect(problem(draft({ transport: "http", url: "ftp://x" }))).toBe("url");
    expect(problem(draft({ transport: "http", url: "https://x/mcp" }))).toBe(
      "",
    );
    const open = { ...newPair(), key: "TOKEN", secret: true };
    expect(problem(draft({ env: [open] }))).toBe("secret");
  });

  it("sends_text_as_text_a_typed_secret_as_its_new_id_and_a_kept_one_as_it_was", async () => {
    const rows = [
      { ...newPair(), key: "A", value: "plain" },
      { ...newPair(), key: "B", value: "hunter2", secret: true },
      { ...newPair(), key: "C", secret: true, ref: 9 },
      { ...newPair(), key: " ", value: "ignored" },
    ];
    const stored: string[] = [];
    const out = await resolvePairs(rows, async (k, v) => {
      stored.push(`${k}=${v}`);
      return 21;
    });
    expect(out).toEqual({ A: "plain", B: { secret: 21 }, C: { secret: 9 } });
    expect(stored).toEqual(["B=hunter2"]);
  });

  it("keeps_only_the_chosen_way_of_a_setup", () => {
    const d = draft({ args: "-y\npkg", url: "https://x/mcp" });
    expect(inputOf(d, { E: "1" }, { H: "2" }, true)).toMatchObject({
      transport: "stdio",
      command: "npx",
      args: ["-y", "pkg"],
      env: { E: "1" },
      url: "",
      headers: {},
    });
    const h = inputOf(
      { ...d, transport: "http" },
      { E: "1" },
      { H: "2" },
      false,
    );
    expect(h).toMatchObject({
      command: "",
      args: [],
      env: {},
      headers: { H: "2" },
      enabled: false,
    });
  });

  it("starts_a_draft_from_a_stored_server", () => {
    const d = startDraft(server(1, "git", { args: ["a", "b"], bots: [3] }));
    expect(d).toMatchObject({ name: "git", args: "a\nb", bots: [3] });
  });

  it("writes_a_failure_in_words_of_its_code", () => {
    const text = failText({ state: "failed", tools: 0, code: "mcp_timeout" });
    expect(text.length).toBeGreaterThan(0);
    expect(text).not.toContain("mcp_timeout");
    expect(failText({ state: "failed", tools: 0, error: "boom" })).toBe("boom");
  });

  it("drops_the_server_prefix_from_a_tool_name", () => {
    expect(shortName("git", "mcp__git__echo")).toBe("echo");
    expect(shortName("git", "echo")).toBe("echo");
  });
});
