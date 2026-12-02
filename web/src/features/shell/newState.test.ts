import { describe, expect, it } from "vitest";
import type { Bot, Provider } from "../../lib/api";
import {
  canCreateGroup,
  defaultModel,
  nameTaken,
  parseChoice,
} from "./newState";

const bot = (name: string) => ({ name }) as Bot;
const prov = (id: number, models: string[]) => ({ id, models }) as Provider;

describe("newState", () => {
  it("name_is_taken_ignoring_case_and_spaces", () => {
    const bots = [bot("小研"), bot("Ann")];
    expect(nameTaken(bots, " ann ")).toBe(true);
    expect(nameTaken(bots, "小研")).toBe(true);
    expect(nameTaken(bots, "寫作")).toBe(false);
    expect(nameTaken(bots, "  ")).toBe(false);
  });

  it("default_model_is_first_service_with_a_model", () => {
    const got = defaultModel([prov(1, []), prov(2, ["a", "b"])]);
    expect(got?.provider.id).toBe(2);
    expect(got?.model).toBe("a");
    expect(defaultModel([prov(1, [])])).toBeNull();
  });

  it("group_needs_two_members", () => {
    expect(canCreateGroup([1])).toBe(false);
    expect(canCreateGroup([1, 2])).toBe(true);
  });

  it("parses_a_model_choice", () => {
    expect(parseChoice("")).toBeNull();
    expect(parseChoice("3|gpt|x")).toEqual({ id: 3, model: "gpt|x" });
  });
});
