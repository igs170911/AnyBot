import { describe, expect, it } from "vitest";
import type { Secret } from "../../../lib/secretsApi";
import {
  ago,
  type Draft,
  draftProblem,
  filterSecrets,
  isSystemKey,
  lastUsedText,
  toggleBot,
} from "./secrets";

const base: Secret = {
  id: 1,
  kind: "command_key",
  name: "github",
  env_name: "GITHUB_TOKEN",
  hint: "gh 用",
  meta: {},
  bots: [],
  created_ms: 0,
  updated_ms: 0,
  last_used: null,
  used_by: [],
};
const svc: Secret = {
  ...base,
  id: 2,
  kind: "service_key",
  name: "OpenAI",
  env_name: null,
  hint: "",
};

describe("filterSecrets", () => {
  it("filters by tab and search text", () => {
    const all = [base, svc];
    expect(filterSecrets(all, "all", "")).toHaveLength(2);
    expect(filterSecrets(all, "service_key", "")).toEqual([svc]);
    expect(filterSecrets(all, "all", " git ")).toEqual([base]);
    expect(filterSecrets(all, "all", "github_token")).toEqual([base]);
    expect(filterSecrets(all, "command_key", "openai")).toEqual([]);
  });
});

describe("isSystemKey", () => {
  it("is a key AnyBot made for itself, not one a service uses", () => {
    const by = (code: string) => `@i18n:{"code":"${code}","params":{}}`;
    expect(isSystemKey({ ...svc, used_by: [by("used_by_https")] })).toBe(true);
    expect(isSystemKey({ ...svc, used_by: [by("used_by_push")] })).toBe(true);
    expect(isSystemKey({ ...svc, used_by: [by("used_by_service")] })).toBe(
      false,
    );
    expect(isSystemKey(svc)).toBe(false);
  });
});

describe("times", () => {
  it("says how long ago", () => {
    expect(ago(0, 30_000)).toBe("剛剛");
    expect(ago(0, 5 * 60_000)).toBe("5 分鐘前");
    expect(ago(0, 3 * 3_600_000)).toBe("3 小時前");
    expect(ago(0, 2 * 86_400_000)).toBe("2 天前");
  });
  it("describes the last use", () => {
    expect(lastUsedText(base)).toBe("還沒用過");
    const used = {
      ...base,
      last_used: { at_ms: 0, by: "甲", purpose: "gh pr list" },
    };
    expect(lastUsedText(used, 120_000)).toBe("甲、2 分鐘前、gh pr list");
  });
});

describe("draftProblem", () => {
  const ok: Draft = {
    kind: "command_key",
    name: "github",
    env_name: "GITHUB_TOKEN",
    value: "v",
    hint: "",
    bots: [],
  };
  it("accepts a good draft and names the first problem otherwise", () => {
    expect(draftProblem(ok, false)).toBe("");
    expect(draftProblem({ ...ok, name: " " }, false)).toContain("名稱");
    expect(draftProblem({ ...ok, name: "a{b" }, false)).toContain("大括號");
    expect(draftProblem({ ...ok, env_name: "1X" }, false)).toContain(
      "環境變數",
    );
    expect(draftProblem({ ...ok, value: "" }, false)).toContain("值");
  });
  it("lets an edit leave the value empty (keeps the old one)", () => {
    expect(draftProblem({ ...ok, value: "" }, true)).toBe("");
    expect(
      draftProblem(
        { ...ok, kind: "service_key", env_name: "", value: "k" },
        false,
      ),
    ).toBe("");
  });
});

describe("toggleBot", () => {
  it("adds and removes, sorted", () => {
    expect(toggleBot([3], 1)).toEqual([1, 3]);
    expect(toggleBot([1, 3], 1)).toEqual([3]);
  });
});
