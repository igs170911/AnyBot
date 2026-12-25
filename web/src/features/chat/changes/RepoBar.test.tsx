import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import type { Pull, RepoState } from "../../../lib/api/repo";
import { push } from "../../../lib/chatKit.testutil";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { thread } from "../../../lib/fixtures.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { RepoBar } from "./RepoBar";
import { CHECKS_MS } from "./useRepo";

vi.mock("../../../lib/eventStream", async (orig) =>
  (await import("../../../lib/chatKit.testutil")).streamMock(await orig()),
);

afterEach(() => {
  cleanup();
  resetToasts();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const REPO = "GET /threads/:id/repo";
const PULL = "GET /threads/:id/repo/pull";
const SEND = "POST /threads/:id/repo/pull";
const COMMIT = "POST /threads/:id/repo/commit";

const state = (over: Partial<RepoState> = {}): RepoState => ({
  branch: "main",
  base: "main",
  files: [],
  commits: [],
  unpushed: 0,
  github: "me/app",
  own: false,
  ...over,
});
const pr = (over: Partial<Pull> = {}): Pull => ({
  url: "https://github.com/me/app/pull/7",
  number: 7,
  state: "open",
  checks: { passed: 0, failed: 0, pending: 1 },
  why: "",
  ...over,
});

function bar(repo: RepoState, pull: Pull | null = null) {
  const api = fakeApi({
    [REPO]: repo,
    [PULL]: () => reply(200, pull),
    [COMMIT]: { commit: "abc" },
    "GET /threads/:id": thread(1, 1, { title: "修好加法" }),
    "GET /threads/:id/changes": {
      files: [
        { path: "a.mjs", was: null, how: "changed", added: 1, removed: 1 },
      ],
      more: 0,
    },
  });
  render(<RepoBar threadId={1} />);
  return api;
}
const button = (name: string) => screen.getByRole("button", { name });
const tick = (name: string) =>
  screen.getByRole("checkbox", { name }) as HTMLInputElement;

describe("RepoBar", () => {
  it("is not there without git", async () => {
    const api = bar(state());
    api.on(REPO, () => reply(409, { error: "x", code: "repo_none" }));
    act(() => push("project.restored", {}));
    await waitFor(() => expect(api.called(REPO).length).toBeGreaterThan(0));
    cleanup();
    const { container } = render(<RepoBar threadId={1} />);
    await act(async () => {});
    expect(container.textContent).toBe("");
  });

  // INV-work-5
  it("commits what the Bot changed; what the person changed only when ticked", async () => {
    const api = bar(state({ files: ["a.mjs", "mine.txt"] }));
    fireEvent.click(await screen.findByText(t("changes.commit")));
    await screen.findByRole("dialog");
    expect(tick("a.mjs").checked).toBe(true);
    expect(tick("mine.txt").checked).toBe(false);
    expect(screen.getByText(t("changes.notBots"))).toBeTruthy();
    const box = screen.getByLabelText(t("changes.message"));
    expect(box).toHaveProperty("value", "修好加法");
    const go = screen.getAllByRole("button", { name: t("changes.commit") });
    fireEvent.click(go[go.length - 1]);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.called(COMMIT)[0].body).toEqual({
      message: "修好加法",
      files: ["a.mjs"],
    });
  });

  it("in a copy of its own every file is ticked, and a refusal keeps the dialog", async () => {
    const api = bar(state({ own: true, files: ["a.mjs", "b.txt"] }));
    api.on(COMMIT, () => reply(409, { error: "x", code: "project_busy" }));
    fireEvent.click(await screen.findByText(t("changes.commit")));
    await screen.findByRole("dialog");
    expect(tick("b.txt").checked).toBe(true);
    const go = screen.getAllByRole("button", { name: t("changes.commit") });
    fireEvent.click(go[go.length - 1]);
    const why = t("err.project_busy" as never);
    await screen.findByText(t("changes.commitFailed", { why }));
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("opens a pull request with the commits, then shows its checks as they go", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const work = state({ branch: "fix", commits: ["b", "a"], unpushed: 2 });
    const api = bar(work);
    api.on(SEND, () => pr());
    fireEvent.click(await screen.findByText(t("changes.openPull")));
    await screen.findByRole("dialog");
    api.on(REPO, { ...work, unpushed: 0 });
    api.on(PULL, () => pr());
    const go = screen.getAllByRole("button", { name: t("changes.openPull") });
    fireEvent.click(go[go.length - 1]);
    const link = await screen.findByText(t("changes.pull", { n: 7 }));
    expect(link.getAttribute("href")).toBe(pr().url);
    expect(api.called(SEND)[0].body).toEqual({
      title: "修好加法",
      body: "- b\n- a",
    });
    expect(screen.getByText(t("changes.checking"))).toBeTruthy();
    expect(screen.queryByText(t("changes.openPull"))).toBeNull();
    api.on(PULL, () => pr({ checks: { passed: 1, failed: 2, pending: 0 } }));
    await act(() => vi.advanceTimersByTimeAsync(CHECKS_MS));
    await screen.findByText(t("changes.checksBad", { n: 2 }));
    // over: nothing more is asked
    const asked = api.called(PULL).length;
    await act(() => vi.advanceTimersByTimeAsync(CHECKS_MS * 2));
    expect(api.called(PULL)).toHaveLength(asked);
  });

  it("later commits go to the open pull request without asking again", async () => {
    const api = bar(state({ commits: ["b", "a"], unpushed: 1 }), pr());
    api.on(SEND, () => reply(409, { error: "x", code: "repo_nothing" }));
    const label = t("changes.push", { n: 1 });
    fireEvent.click(await screen.findByRole("button", { name: label }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(button(label)).toHaveProperty("disabled", false);
  });

  it("why it could not be opened from here stays after the state is read again", async () => {
    const byHand = pr({ url: "https://github.com/x", number: null, state: "" });
    const api = bar(state({ commits: ["a"], unpushed: 1 }));
    api.on(SEND, () => ({ ...byHand, why: "gh auth login" }));
    fireEvent.click(await screen.findByText(t("changes.openPull")));
    await screen.findByRole("dialog");
    api.on(PULL, () => byHand);
    const go = screen.getAllByRole("button", { name: t("changes.openPull") });
    fireEvent.click(go[go.length - 1]);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.called(REPO)).toHaveLength(2);
    expect(screen.getByText(/gh auth login/)).toBeTruthy();
  });

  it("says where to open the pull request when it cannot be done from here, and when it is merged", async () => {
    const url = "https://github.com/me/app/compare/main...fix?expand=1";
    const none = { passed: 0, failed: 0, pending: 0 };
    const byHand = pr({ url, number: null, state: "", checks: none });
    const api = bar(state({ commits: ["a"] }), byHand);
    const link = await screen.findByText(t("changes.pullByHand"));
    expect(link.getAttribute("href")).toBe(url);
    api.on(PULL, () => pr({ state: "merged" }));
    act(() => push("project.restored", {}));
    expect(await screen.findByText(t("changes.merged"))).toBeTruthy();
  });
});
