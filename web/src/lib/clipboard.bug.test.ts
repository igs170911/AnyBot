//! Property tests for the fixed copy-on-http bug (#689).
import fc from "fast-check";
import { afterEach, describe, it, vi } from "vitest";
import { copyText } from "./clipboard";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

type Way = "secure" | "secure-refuses" | "plain-http" | "nothing-works";

describe("copyText properties", () => {
  // bug: 68aae19d
  it("copies exactly the text in every kind of page, going through the textarea when navigator.clipboard is not there", async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.string({ maxLength: 40 }),
        fc.constantFrom<Way>(
          "secure",
          "secure-refuses",
          "plain-http",
          "nothing-works",
        ),
        async (text, way) => {
          const written: string[] = [];
          vi.stubGlobal(
            "isSecureContext",
            way === "secure" || way === "secure-refuses",
          );
          const clipboard =
            way === "plain-http"
              ? undefined
              : {
                  writeText: async (t: string) => {
                    if (way === "secure-refuses") throw new Error("denied");
                    written.push(t);
                  },
                };
          vi.stubGlobal("navigator", { clipboard });
          (
            document as unknown as { execCommand: (c: string) => boolean }
          ).execCommand = (c) => {
            const area = document.querySelector("textarea");
            if (way === "nothing-works" || c !== "copy" || !area) return false;
            written.push(area.value);
            return true;
          };
          const ok = await copyText(text);
          const left = document.querySelectorAll("textarea").length;
          if (way === "nothing-works") return !ok && left === 0;
          return (
            ok && written.length === 1 && written[0] === text && left === 0
          );
        },
      ),
    );
  });
});
