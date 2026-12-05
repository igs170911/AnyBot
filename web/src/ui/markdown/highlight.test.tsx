import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  highlight,
  knownLanguage,
  languageReady,
  loadLanguage,
} from "./highlight";

describe("highlight", () => {
  it("knows_aliases_and_rejects_unknown_languages", () => {
    expect(knownLanguage("PY")).toBe(true);
    expect(knownLanguage("c++")).toBe(true);
    expect(knownLanguage("klingon")).toBe(false);
  });

  it("returns_the_plain_text_until_the_grammar_is_loaded", async () => {
    expect(languageReady("rs")).toBe(false);
    expect(highlight("fn main() {}", "rs")).toBe("fn main() {}");
    await loadLanguage("rs");
    expect(languageReady("rust")).toBe(true);
    await loadLanguage("rs");
    expect(languageReady("rs")).toBe(true);
  });

  it("wraps_tokens_in_classed_spans_once_loaded", async () => {
    await loadLanguage("python");
    const { container } = render(
      <pre>{highlight("def f():\n    return 1", "py")}</pre>,
    );
    expect(container.textContent).toBe("def f():\n    return 1");
    const kw = [...container.querySelectorAll("span")].find(
      (s) => s.textContent === "def",
    );
    expect(kw?.className).toContain("hljs-keyword");
  });

  // FR-chat-24
  it("unknown_or_missing_language_gives_the_code_back", async () => {
    await loadLanguage("klingon");
    expect(languageReady("klingon")).toBe(false);
    expect(highlight("x", "klingon")).toBe("x");
    expect(highlight("x", undefined)).toBe("x");
  });

  it("loads_every_supported_grammar", async () => {
    const langs = [
      "bash",
      "c",
      "cpp",
      "csharp",
      "css",
      "diff",
      "go",
      "java",
      "javascript",
      "json",
      "kotlin",
      "markdown",
      "python",
      "ruby",
      "rust",
      "sql",
      "swift",
      "typescript",
      "xml",
      "yaml",
    ];
    for (const l of langs) {
      expect(knownLanguage(l)).toBe(true);
      await loadLanguage(l);
      expect(languageReady(l)).toBe(true);
    }
    await loadLanguage("klingon");
    expect(languageReady("klingon")).toBe(false);
  });
});
