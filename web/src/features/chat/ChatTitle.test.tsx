import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { thread } from "../../lib/fixtures.testutil";
import { ChatTitle } from "./ChatTitle";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("ChatTitle", () => {
  it("names the project the conversation works in, with the way to all of them", async () => {
    fakeApi({
      "GET /threads/:id": thread(5, 1, { title: "Hi", project: "/code/app" }),
    });
    render(<ChatTitle threadId={5} />);
    const link = await screen.findByLabelText(
      t("code.openAll", { dir: "/code/app" }),
    );
    expect(link.getAttribute("href")).toBe("#/code");
    expect(link.textContent).toBe("app");
  });

  it("a plain conversation shows none", async () => {
    fakeApi({ "GET /threads/:id": thread(5, 1, { title: "Hi" }) });
    render(<ChatTitle threadId={5} />);
    await screen.findByText("Hi");
    expect(screen.queryByRole("link")).toBeNull();
  });
});
