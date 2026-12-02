import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Markdown } from "../markdown/Markdown";

const ID = "cd".repeat(16);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function answer(file: unknown) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({
      ok: file !== null,
      status: file === null ? 404 : 200,
      json: async () => (file === null ? { error: "x" } : { file, views: [] }),
    })),
  );
}

describe("a link to an output file", () => {
  it("shows_as_a_small_card_with_name_and_size", async () => {
    answer({
      id: ID,
      name: "report.pdf",
      bytes: 2048,
      mime: "application/pdf",
      kind: "doc",
      dir: "out",
      bot_id: 1,
      thread_id: 1,
      machine: "host",
      created_ms: 0,
      sha12: "abc",
      viewed: false,
    });
    render(<Markdown text={`看這份：[週報](/api/files/${ID}/content)`} />);
    const card = await screen.findByRole("button", { name: /report\.pdf/ });
    expect(card.textContent).toContain("2.0 KB");
    expect(screen.queryByText("週報")).toBeNull();
  });

  it("stays_an_ordinary_link_when_the_file_is_not_there", async () => {
    answer(null);
    render(<Markdown text={`[週報](/api/files/${ID})`} />);
    await waitFor(() => expect(screen.getByText("週報")).toBeTruthy());
    expect(screen.queryByRole("button", { name: /report/ })).toBeNull();
  });
});
