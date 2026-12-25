import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot, thread } from "../../lib/fixtures.testutil";
import { EmptyState } from "./EmptyState";
import { pickSuggestions, projectSuggestions } from "./suggestions";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const show = (threadId: number | null) =>
  render(
    <EmptyState
      bot={bot(1)}
      threadId={threadId}
      send={() => {}}
      fill={() => {}}
    />,
  );

describe("EmptyState", () => {
  it("in a project it offers things to do with the code", async () => {
    fakeApi({
      "GET /threads/:id": thread(5, 1, { project: "/code/app" }),
      "GET /bot-templates": { templates: [] },
    });
    show(5);
    for (const text of projectSuggestions()) await screen.findByText(text);
    screen.getByText(t("chat.introProject", { name: "app" }));
    expect(screen.queryByText(pickSuggestions(null)[0])).toBeNull();
  });

  it("anywhere else it offers the usual ones", async () => {
    fakeApi({
      "GET /threads/:id": thread(5, 1),
      "GET /bot-templates": { templates: [] },
    });
    show(5);
    await screen.findByText(pickSuggestions(null)[0]);
  });

  it("a Bot with no conversation yet gets the usual ones too", async () => {
    fakeApi({ "GET /bot-templates": { templates: [] } });
    show(null);
    await screen.findByText(pickSuggestions(null)[0]);
  });
});
