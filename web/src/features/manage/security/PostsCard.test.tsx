import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { PostsCard, spanFrom } from "./PostsCard";

vi.mock("../../../lib/eventStream", () => ({
  onServerEvent: () => () => {},
}));

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const post = {
  id: 1,
  profile_id: 1,
  bot_id: 7,
  thread_id: 3,
  site: "forum.test",
  post_url: "forum.test/t/1",
  sent_url: "https://forum.test/t/1#c1",
  text: "hello there",
  created_ms: Date.now() - 5 * 60_000,
};

describe("PostsCard", () => {
  // FR-br-22
  it("lists_what_was_sent_with_the_bot_and_a_link", async () => {
    fakeApi({
      "GET /browser/posts": { posts: [post] },
      "GET /bots": { bots: [{ id: 7, name: "Ann" }] },
    });
    render(<PostsCard />);
    expect(await screen.findByText("forum.test")).toBeTruthy();
    expect(screen.getByText(/Ann/)).toBeTruthy();
    expect(screen.getByRole("link").getAttribute("href")).toBe(
      "https://forum.test/t/1#c1",
    );
  });

  // FR-br-22
  it("asks_again_with_the_site_and_the_time_span_chosen", async () => {
    const api = fakeApi({
      "GET /browser/posts": { posts: [] },
      "GET /bots": { bots: [] },
    });
    render(<PostsCard />);
    expect(await screen.findByText(t("security.posts.none"))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("security.posts.site")), {
      target: { value: "forum.test" },
    });
    fireEvent.click(
      screen.getByRole("radio", { name: t("tasks.filter.week") }),
    );
    await waitFor(() => {
      const last = api.called("GET /browser/posts").at(-1);
      expect(last?.url.searchParams.get("site")).toBe("forum.test");
      expect(last?.url.searchParams.get("from")).not.toBeNull();
    });
  });

  it("a_span_starts_today_or_seven_or_thirty_days_back", () => {
    const now = new Date(2026, 11, 10, 15, 30).getTime();
    expect(spanFrom("any", now)).toBeUndefined();
    expect(spanFrom("today", now)).toBe(new Date(2026, 11, 10).getTime());
    expect(now - (spanFrom("week", now) ?? 0)).toBe(7 * 24 * 3600 * 1000);
    expect(now - (spanFrom("month", now) ?? 0)).toBe(30 * 24 * 3600 * 1000);
  });
});
