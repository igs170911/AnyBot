import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setMentionBots } from "../lib/mentions";
import { MentionText } from "./Mention";
import { Markdown } from "./markdown/Markdown";

afterEach(() => {
  act(() => setMentionBots([], []));
  window.location.hash = "";
});

describe("Mention", () => {
  it("links a known Bot to its chat", () => {
    act(() => setMentionBots([{ id: 7, name: "小研" }], []));
    render(<MentionText text="找 @小研 幫忙" />);
    const a = screen.getByText("@小研");
    a.click();
    expect(window.location.hash).toBe("#/chat/7");
  });
  it("shows a deleted Bot grey and not clickable", () => {
    act(() => setMentionBots([], [{ id: 8, name: "舊" }]));
    render(<MentionText text="@舊" />);
    const el = screen.getByText("@舊");
    expect(el.className).toContain("gone");
    expect(el.tagName).toBe("SPAN");
  });
  it("tags mentions in Markdown but not in code", () => {
    act(() => setMentionBots([{ id: 7, name: "小研" }], []));
    const { container } = render(
      <Markdown text={"hi @小研\n\n`@小研`\n\n```\n@小研\n```"} />,
    );
    expect(container.querySelectorAll("a.mention")).toHaveLength(1);
  });
});
