import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { PagesPage } from "./PagesPage";

const SAMPLE_LIST = {
  pages: [
    {
      id: "p_abc123",
      title: "Q4 KPI Dashboard",
      summary: "Monthly metrics",
      bot_id: 1,
      thread_id: 10,
      version: 2,
      pinned: true,
      created_ms: 1700000000000,
      updated_ms: 1700000100000,
    },
  ],
};

const SAMPLE_DETAIL = {
  ...SAMPLE_LIST.pages[0],
  code: '<ab-card title="KPI">42</ab-card>',
  versions: [
    { version: 2, title: "Q4 KPI Dashboard", created_ms: 1700000100000 },
    { version: 1, title: "Q4 KPI Dashboard", created_ms: 1700000000000 },
  ],
};

describe("PagesPage", () => {
  it("lists pages and opens detail view with source toggle", async () => {
    fakeApi({
      "GET /pages": SAMPLE_LIST,
      "GET /pages/:id": SAMPLE_DETAIL,
    });
    const { rerender } = render(<PagesPage bots={[]} />);
    expect(await screen.findByText("Q4 KPI Dashboard")).toBeTruthy();

    rerender(<PagesPage pageId="p_abc123" bots={[]} />);
    await waitFor(() => {
      expect(screen.getByTitle("Q4 KPI Dashboard")).toBeTruthy();
    });

    fireEvent.click(screen.getByLabelText("原始碼"));
    expect(
      await screen.findByText('<ab-card title="KPI">42</ab-card>'),
    ).toBeTruthy();
  });
});
