import { afterEach, expect, it } from "vitest";
import { setLang } from "../i18n";
import { errorText } from "./apiError";

afterEach(() => setLang("zh-TW"));

it("translates_a_coded_error_with_params", () => {
  const body = {
    error: "密碼至少要 8 個字",
    code: "password_short",
    params: { n: "8" },
  };
  expect(errorText(400, body)).toBe("密碼至少要 8 個字");
  setLang("en");
  expect(errorText(400, body)).toBe("The password needs at least 8 characters");
});

it("falls_back_to_the_server_text_or_status", () => {
  expect(errorText(500, { error: "x", code: "nope" })).toBe("x");
  expect(errorText(502, null)).toBe("錯誤 502");
  setLang("en");
  expect(errorText(502, null)).toBe("Error 502");
});
