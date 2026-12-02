import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setLang } from "../i18n";
import { durationText, toolsOf, tzMinutes } from "./activityState";
import type { PlanRow, Provider } from "./api";
import { localityLabel, sendsTo } from "./destination";
import {
  actionsOf,
  actionText,
  categories,
  categoryText,
  machineText,
  noteText,
  resultText,
  unreadableText,
} from "./gateText";
import { resetClock, resetText, rowReset } from "./planReset";
import { go, replace, useRoute } from "./router";

afterEach(() => {
  cleanup();
  setLang("zh-TW");
  location.hash = "";
});

describe("plan reset words", () => {
  const now = new Date(2026, 11, 3, 8, 0);
  it("same_day_shows_the_clock_other_days_add_the_weekday", () => {
    expect(resetClock(new Date(2026, 11, 3, 9, 5).getTime(), now)).toBe(
      "09:05",
    );
    const other = resetClock(new Date(2026, 11, 5, 9, 5).getTime(), now);
    expect(other).toMatch(/09:05$/);
    expect(other.length).toBeGreaterThan(5);
  });
  it("resetText_wraps_the_clock_in_the_language", () => {
    const ms = new Date(2026, 11, 3, 9, 5).getTime();
    expect(resetText(ms, now)).toBe("09:05 重置");
    setLang("en");
    expect(resetText(ms, now)).toContain("09:05");
  });
  it("rowReset_prefers_the_exact_time_else_the_agents_words", () => {
    const row = (over: Partial<PlanRow>): PlanRow => ({
      label: "x",
      used_percent: null,
      resets_at_ms: null,
      reset_text: null,
      severity: null,
      ...over,
    });
    expect(
      rowReset(
        row({
          resets_at_ms: new Date(2026, 11, 3, 10, 0).getTime(),
          reset_text: "later",
        }),
        now,
      ),
    ).toBe("10:00 重置");
    expect(rowReset(row({ reset_text: "明天" }), now)).toBe("明天");
    expect(rowReset(row({}), now)).toBe("");
  });
});

describe("activity numbers", () => {
  it("durations_roll_over_seconds_minutes_hours", () => {
    expect(durationText(45_000)).toBe("45 秒");
    expect(durationText(200_000)).toContain("3");
    expect(durationText(200_000)).toContain("20");
    expect(durationText(3_900_000)).toContain("1");
    expect(durationText(3_900_000)).toContain("5");
  });
  it("tzMinutes_is_minus_the_js_offset", () => {
    expect(tzMinutes(0)).toBe(-new Date(0).getTimezoneOffset());
  });
  it("toolsOf_keeps_one_bot_and_sorts_by_use", () => {
    expect(
      toolsOf(
        [
          { bot_id: 1, tool: "a", n: 1 },
          { bot_id: 2, tool: "b", n: 9 },
          { bot_id: 1, tool: "c", n: 5 },
        ],
        1,
      ).map((x) => x.tool),
    ).toEqual(["c", "a"]);
  });
});

describe("router", () => {
  it("go_sets_the_hash_replace_swaps_it_and_useRoute_follows", () => {
    const { result } = renderHook(() => useRoute());
    expect(result.current).toEqual({ page: "chat", view: "" });
    act(() => {
      go("#/manage/models");
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(result.current).toEqual({
      page: "manage",
      item: "models",
      sub: undefined,
    });
    const before = history.length;
    act(() => {
      replace("#/chat/4");
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    });
    expect(history.length).toBe(before);
    expect(result.current).toMatchObject({ page: "chat", bot: 4 });
  });
});

describe("gate text corners", () => {
  it("unknown_values_are_shown_as_they_came", () => {
    expect(categoryText("zzz")).toBe("zzz");
    expect(actionText("*")).toBe("全部");
    expect(actionText("zzz")).toBe("zzz");
    expect(resultText("weird")).toBe("weird");
    expect(machineText("m1")).toBe("m1");
    expect(noteText("@no_such_note")).toBe("@no_such_note");
    expect(noteText("plain")).toBe("plain");
    expect(unreadableText("no_such_code")).toBe("no_such_code");
    expect(categories()).toContain("file");
    expect(actionsOf("browser")).toContain("click");
    expect(actionsOf("zzz")).toEqual([]);
  });
});

describe("destination", () => {
  const p = (over: Partial<Provider>) =>
    ({
      name: "S",
      mode: "api",
      base_url: "https://api.x.com/v1",
      locality: "cloud",
      ...over,
    }) as Provider;
  it("names_the_host_and_where_it_is", () => {
    const s = sendsTo(p({}));
    expect(s).toContain("api.x.com");
    expect(s).toContain(localityLabel("cloud"));
  });
  it("an_unparsable_address_is_shown_whole_and_an_agent_names_itself", () => {
    expect(sendsTo(p({ base_url: "not a url" }))).toContain("not a url");
    expect(sendsTo(p({ mode: "agent", name: "Claude Code" }))).toContain(
      "Claude Code",
    );
  });
});
