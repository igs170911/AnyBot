import { beforeEach, expect, test, vi } from "vitest";

// a fresh copy of the module, as a page just opened has it
beforeEach(() => vi.resetModules());

test("English is shown once its texts are here, and not when Chinese was chosen meanwhile", async () => {
  const { getLang, loadEnglish, setLang, t } = await import(".");
  const zh = t("system.language.label");
  setLang("en");
  expect(getLang()).toBe("zh-TW");
  expect(t("system.language.label")).toBe(zh);
  setLang("zh-TW");
  await loadEnglish();
  expect(getLang()).toBe("zh-TW");
  setLang("en");
  expect(getLang()).toBe("en");
  expect(t("system.language.label")).not.toBe(zh);
});

test("a page that waits for the English texts changes by itself", async () => {
  const { getLang, setLang } = await import(".");
  setLang("en");
  await vi.waitFor(() => expect(getLang()).toBe("en"));
  expect(document.documentElement.lang).toBe("en");
});
