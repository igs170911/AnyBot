import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ModelEvent } from "../../lib/api";
import { BtwPanel } from "./BtwPanel";
import { type Btw, useBtw } from "./useBtw";

/** One request to `/btw`: the test sends its events and ends it. */
type Call = {
  url: string;
  body: { question: string; earlier: { question: string; answer: string }[] };
  signal: AbortSignal;
  send: (e: ModelEvent) => Promise<void>;
  end: () => Promise<void>;
};
let calls: Call[] = [];

beforeEach(() => {
  calls = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      const enc = new TextEncoder();
      let ctl!: ReadableStreamDefaultController;
      const body = new ReadableStream({
        start(c) {
          ctl = c;
        },
      });
      const signal = init.signal as AbortSignal;
      signal.addEventListener("abort", () => ctl.error(signal.reason));
      calls.push({
        url,
        body: JSON.parse(init.body as string),
        signal,
        send: (e) =>
          act(async () =>
            ctl.enqueue(enc.encode(`data: ${JSON.stringify(e)}\n\n`)),
          ),
        end: () => act(async () => ctl.close()),
      });
      return new Response(body);
    }),
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const errors = { provider: () => undefined, fallback: null, botId: 1 };
let btw: Btw;
const onUse = vi.fn();
function Host({ thread }: { thread: number | null }) {
  btw = useBtw(thread);
  return <BtwPanel btw={btw} errors={errors} onUse={onUse} />;
}
const panel = () => screen.queryByRole("region", { name: t("chat.btw.title") });
const ask = async (question: string) => {
  const before = calls.length;
  act(() => void btw.ask(question));
  await waitFor(() => expect(calls).toHaveLength(before + 1));
  return calls[before] as Call;
};
const answer = async (c: Call, text: string) => {
  await c.send({ type: "text_delta", text });
  await c.send({ type: "done", reason: "stop" });
  await c.end();
};

describe("the side question", () => {
  it("streams_its_answer_and_the_next_one_knows_of_it", async () => {
    render(<Host thread={7} />);
    expect(panel()).toBeNull();
    const first = await ask("做到哪了？");
    expect(first.url).toBe("/api/threads/7/btw");
    expect(first.body).toEqual({ question: "做到哪了？", earlier: [] });
    expect(panel()?.textContent).toContain("做到哪了？");
    await first.send({ type: "text_delta", text: "做到" });
    await waitFor(() => expect(panel()?.textContent).toContain("做到"));
    expect(screen.queryByText(t("chat.btw.use"))).toBeNull();
    await answer(first, "一半");
    fireEvent.click(await screen.findByText(t("chat.btw.use")));
    expect(onUse).toHaveBeenCalledWith("做到一半");

    const more = screen.getByLabelText(t("chat.btw.more"));
    fireEvent.change(more, { target: { value: " 還要多久？ " } });
    fireEvent.keyDown(more, { key: "Enter" });
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(calls[1]?.body).toEqual({
      question: "還要多久？",
      earlier: [{ question: "做到哪了？", answer: "做到一半" }],
    });
    expect((more as HTMLInputElement).value).toBe("");
  });

  it("a_failure_says_why_and_can_be_tried_again", async () => {
    render(<Host thread={7} />);
    const first = await ask("在嗎");
    await first.send({ type: "error", kind: "unreachable", message: "x" });
    await first.end();
    const note = await screen.findByRole("alert");
    expect(note.textContent).toContain(
      t("chat.err.unreachable", { name: t("chat.err.service") }),
    );
    fireEvent.click(screen.getByText(t("common.retry")));
    await waitFor(() => expect(calls).toHaveLength(2));
    // what failed is not told as an answer
    expect(calls[1]?.body).toEqual({ question: "在嗎", earlier: [] });
    await answer(calls[1] as Call, "在");
    await screen.findByText("在");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("an_answer_that_breaks_off_is_a_failure", async () => {
    render(<Host thread={7} />);
    const first = await ask("在嗎");
    await first.send({ type: "text_delta", text: "我" });
    await first.end();
    expect((await screen.findByRole("alert")).textContent).toContain(
      t("chat.btw.cut"),
    );
  });

  it("closing_or_another_thread_stops_the_model_and_forgets", async () => {
    const { rerender } = render(<Host thread={7} />);
    const first = await ask("一");
    fireEvent.click(screen.getByRole("button", { name: t("chat.btw.close") }));
    expect(first.signal.aborted).toBe(true);
    expect(panel()).toBeNull();
    const second = await ask("二");
    const more = screen.getByLabelText(t("chat.btw.more"));
    fireEvent.keyDown(more, { key: "Escape", isComposing: true });
    expect(second.signal.aborted).toBe(false);
    expect(second.body.earlier).toEqual([]);
    rerender(<Host thread={8} />);
    expect(second.signal.aborted).toBe(true);
    await waitFor(() => expect(panel()).toBeNull());
  });

  it("cannot_ask_before_the_thread_is_open", () => {
    render(<Host thread={null} />);
    let took = true;
    act(() => {
      took = btw.ask("在嗎");
    });
    expect(took).toBe(false);
    expect(panel()).toBeNull();
  });
});
