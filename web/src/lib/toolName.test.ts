import fc from "fast-check";
import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { toolName } from "./toolName";

afterEach(() => setLang("zh-TW"));

describe("toolName", () => {
  it("says_what_a_tool_does_in_both_languages", () => {
    expect(toolName("shell")).toBe("執行指令");
    expect(toolName("now")).toBe("看現在的時間");
    setLang("en");
    expect(toolName("shell")).toBe("Run a command");
    // words shared with the approval card start with a capital here
    expect(toolName("web_search")).toBe("Search the web");
  });

  it("a_connected_server_s_tool_names_the_server", () => {
    expect(toolName("mcp__github__list_issues")).toBe("github · list_issues");
  });

  it("any_other_name_stays_and_is_never_a_key_or_empty", () => {
    fc.assert(
      fc.property(fc.string({ minLength: 1 }), (n) => {
        const name = toolName(`zz_${n}`);
        expect(name).toBe(`zz_${n}`);
      }),
    );
  });
});
