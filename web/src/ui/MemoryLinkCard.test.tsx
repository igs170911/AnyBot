import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { MemoryLinkCard, memoryIdOf } from "./MemoryLinkCard";
import { Markdown } from "./markdown/Markdown";

afterEach(cleanup);

describe("MemoryLinkCard", () => {
  it("reads_a_note_id_from_a_memory_link", () => {
    expect(memoryIdOf("#/memory/12")).toBe(12);
    expect(memoryIdOf("http://10.0.0.2:7700/#/memory/3")).toBe(3);
    expect(memoryIdOf("#/memory/")).toBeNull();
    expect(memoryIdOf("https://example.com/memory/3")).toBeNull();
    expect(memoryIdOf(undefined)).toBeNull();
  });

  it("is_a_link_to_the_note", () => {
    render(<MemoryLinkCard id={5}>王小明</MemoryLinkCard>);
    expect(screen.getByRole("link").getAttribute("href")).toBe("#/memory/5");
  });

  // the memory half of FR-chat-28
  it("shows_a_link_in_a_reply_as_a_small_card", () => {
    const { container } = render(<Markdown text="見 [王小明](#/memory/5)。" />);
    const card = container.querySelector("a.ui-mem-card");
    expect(card?.getAttribute("href")).toBe("#/memory/5");
    expect(card?.textContent).toBe("王小明");
  });
});
