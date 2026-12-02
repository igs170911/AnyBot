import { describe, expect, it } from "vitest";
import { promptText } from "./stepPrompt";

describe("promptText", () => {
  it("puts_every_message_under_its_role_and_names_tool_calls", () => {
    const text = promptText({
      step: 2,
      messages: [
        { role: "user", parts: [{ type: "text", text: "hello" }] },
        {
          role: "assistant",
          parts: [{ type: "tool_use", id: "a", name: "shell", args: { c: 1 } }],
        },
        {
          role: "user",
          parts: [{ type: "tool_result", id: "a", text: "done", error: false }],
        },
      ],
    });
    expect(text).toBe(
      '[user]\nhello\n\n[assistant]\nshell {"c":1}\n\n[user]\ndone',
    );
  });
});
