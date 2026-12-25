import { describe, expect, it } from "vitest";
import { guessType } from "./mime";

describe("guessType", () => {
  it("knows_pictures_documents_tables_and_code_by_name", () => {
    expect(guessType("a.PNG")).toEqual({ mime: "image/png", kind: "image" });
    expect(guessType("notes.md").kind).toBe("doc");
    expect(guessType("t.csv").kind).toBe("sheet");
    expect(guessType("main.rs")).toEqual({ mime: "text/plain", kind: "code" });
    // the server calls these code as well
    for (const f of ["add.mjs", "a.cs", "a.hpp", "run.bash"])
      expect(guessType(f).kind).toBe("code");
    expect(guessType("page.html").mime).toBe("text/html");
  });

  it("shows_nothing_it_does_not_know", () => {
    expect(guessType("blob.bin")).toEqual({
      mime: "application/octet-stream",
      kind: "other",
    });
    expect(guessType("README")).toEqual({
      mime: "application/octet-stream",
      kind: "other",
    });
  });
});
