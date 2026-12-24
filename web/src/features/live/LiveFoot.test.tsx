import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { Showing, ShowStep } from "../../lib/api/show";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { LiveFoot } from "./LiveFoot";

const step = (s: Partial<ShowStep>): ShowStep => ({
  act: "click",
  role: "button",
  name: "",
  to: "",
  place: "Shop",
  text: null,
  hidden: false,
  ...s,
});
const STEPS = [
  step({ name: "匯出" }),
  step({ act: "type", name: "日期", text: "週一" }),
  step({ act: "type", name: "密碼", hidden: true }),
  step({}),
];
const none: Showing = { on: false, steps: [], full: false };
const CARD = {
  id: 7,
  source: "bot",
  source_ref: "1",
  name: "shop 匯出",
  description: "shop：匯出時用",
  files: [{ path: "SKILL.md", size: 10, script: false }],
  scripts: 0,
  update: null,
  bots: [],
};

const foot = (over: Partial<Parameters<typeof LiveFoot>[0]> = {}) =>
  render(
    <LiveFoot
      thread={5}
      here
      taken={false}
      take={() => Promise.resolve()}
      {...over}
    />,
  );
const button = (name: string) => screen.getByRole("button", { name });

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it("starts, is checked step by step, and becomes a draft to keep", async () => {
  let now = none;
  const calls = fakeApi({
    "GET /threads/:id/show": () => now,
    "PUT /threads/:id/show": () => {
      now = { on: true, steps: STEPS, full: false };
      return now;
    },
    "POST /threads/:id/show/learn": () => {
      now = none;
      return CARD;
    },
  });
  foot({ machine: 1 });
  fireEvent.click(button(t("threads.live.show.start")));
  await screen.findByText(t("threads.live.show.on", { n: 4 }));
  expect(calls.called("PUT /threads/:id/show")[0]?.body).toEqual({
    machine: 1,
  });
  fireEvent.click(button(t("threads.live.show.done")));
  await screen.findByRole("dialog");
  screen.getByText("點「匯出」");
  screen.getByText("在「日期」填「週一」");
  screen.getByText("在「密碼」打字（內容沒有記下）");
  const learn = button(t("threads.live.show.learn")) as HTMLButtonElement;
  expect(learn.disabled).toBe(true);
  fireEvent.click(
    button(t("threads.live.show.remove", { what: "點一個沒有名字的地方" })),
  );
  fireEvent.change(
    screen.getByRole("textbox", { name: t("threads.live.show.goal") }),
    { target: { value: " 匯出訂單 " } },
  );
  fireEvent.click(learn);
  await screen.findByRole("dialog", { name: "shop 匯出" });
  expect(calls.called("POST /threads/:id/show/learn")[0]?.body).toEqual({
    goal: "匯出訂單",
    keep: [0, 1, 2],
  });
  // the steps are over once the draft is made: told so, the draft still waits for the person's answer
  await screen.findByRole(
    "button",
    { name: t("threads.live.show.start") },
    { timeout: 5_000 },
  );
  screen.getByRole("dialog", { name: "shop 匯出" });
});

it("keeps the steps when the model does not answer, and can be forgotten", async () => {
  const calls = fakeApi({
    "GET /threads/:id/show": { on: true, steps: STEPS, full: true },
    "DELETE /threads/:id/show": none,
  });
  foot();
  await screen.findByText(t("threads.live.show.on", { n: 4 }));
  fireEvent.click(button(t("threads.live.show.done")));
  await screen.findByText(t("threads.live.show.full", { n: 4 }));
  fireEvent.change(
    screen.getByRole("textbox", { name: t("threads.live.show.goal") }),
    { target: { value: "x" } },
  );
  fireEvent.click(button(t("threads.live.show.learn")));
  await screen.findByRole("alert");
  screen.getByText("點「匯出」");
  fireEvent.click(button(t("common.cancel")));
  fireEvent.click(button(t("threads.live.show.stop")));
  await waitFor(() => button(t("threads.live.show.start")));
  expect(calls.called("DELETE /threads/:id/show")).toHaveLength(1);
});

it("is not offered for a picture of another machine", async () => {
  fakeApi({ "GET /threads/:id/show": none });
  foot({ here: false, taken: true });
  button(t("threads.live.giveBack"));
  expect(
    screen.queryByRole("button", { name: t("threads.live.show.start") }),
  ).toBeNull();
});
