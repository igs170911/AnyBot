import { describe, expect, it } from "vitest";
import type { SlashSkill } from "../../lib/api";
import {
  applySlash,
  btwQuestion,
  isCommand,
  matchSkills,
  slashQuery,
  withAgent,
  withCommands,
  withQuote,
} from "./slash";

const sk = (name: string): SlashSkill => ({
  id: 1,
  name,
  description: "",
  hint: "",
});

describe("slashQuery", () => {
  it("opens_for_a_slash_at_the_start_and_follows_the_word", () => {
    expect(slashQuery("/", 1)).toEqual({ query: "" });
    expect(slashQuery("/xl", 3)).toEqual({ query: "xl" });
  });

  it("is_closed_after_a_space_or_in_the_middle_of_a_text", () => {
    expect(slashQuery("/xlsx 把", 8)).toBeNull();
    expect(slashQuery("看 /xl", 6)).toBeNull();
    expect(slashQuery("/etc/hosts", 10)).toBeNull();
    expect(slashQuery("hello", 5)).toBeNull();
  });

  it("is_closed_when_the_caret_is_in_a_later_word", () => {
    expect(slashQuery("/x yz", 4)).toBeNull();
  });
});

describe("matchSkills and applySlash", () => {
  it("names_that_start_with_the_text_come_first", () => {
    const got = matchSkills([sk("web-design"), sk("pdf"), sk("design")], "de");
    expect(got.map((s) => s.name)).toEqual(["design", "web-design"]);
    expect(matchSkills([sk("pdf")], "")).toHaveLength(1);
  });

  it("picking_gives_slash_name_and_a_space", () => {
    expect(applySlash(sk("xlsx"))).toEqual({ text: "/xlsx ", caret: 6 });
  });
});

describe("the commands", () => {
  it("come_first_and_btw_is_there_without_any_skill", () => {
    const names = (l: SlashSkill[]) => l.map((s) => s.name);
    expect(names(withCommands([]))).toEqual(["btw"]);
    const got = withCommands(["pdf", "plan", "BTW", "goal", "xlsx"].map(sk));
    expect(names(got)).toEqual(["btw", "goal", "plan", "pdf", "xlsx"]);
    expect(got[0]?.hint).not.toBe("");
  });

  // INV-acp-3
  it("a_command_of_the_agent_gives_way_to_one_of_anybot_with_its_name", () => {
    const own = [sk("pdf"), sk("plan")];
    const agent = ["init", "review", "PDF", "btw"].map((n) => ({
      ...sk(n),
      agent: "Claude Code",
    }));
    const got = withAgent(own, agent);
    expect(got.map((s) => s.name)).toEqual(["pdf", "plan", "init"]);
    expect(isCommand("/init 用中文", got)).toBe(true);
  });

  it("btw_is_told_from_other_texts", () => {
    expect(btwQuestion("/btw 做到哪了？")).toBe("做到哪了？");
    expect(btwQuestion(" /BTW\n第一行\n第二行 ")).toBe("第一行\n第二行");
    expect(btwQuestion("/btw")).toBe("");
    for (const other of ["/btween x", "說 /btw x", "btw x", "/goal x"])
      expect(btwQuestion(other)).toBeNull();
  });

  it("a_quote_never_stands_in_front_of_a_command", () => {
    expect(withQuote("好", "原文")).toBe("> 原文\n\n好");
    expect(withQuote("/plan 照這個", "原文")).toBe("/plan 照這個\n\n> 原文");
    expect(withQuote("/etc/hosts 是什麼", "原文")).toBe(
      "> 原文\n\n/etc/hosts 是什麼",
    );
  });

  it("a_command_is_told_from_an_answer_that_starts_with_a_slash", () => {
    for (const yes of ["/goal x", "/PLAN", " /btw 哪裡？", "/pdf 做一份"])
      expect(isCommand(yes, [sk("pdf")])).toBe(true);
    for (const no of ["/srv/www", "/tmp", "好", "", "/", "/pdf 做一份"])
      expect(isCommand(no, [])).toBe(false);
  });
});
