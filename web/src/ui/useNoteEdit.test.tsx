import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import fc from "fast-check";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { ApiError } from "../lib/api";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { memoryApi } from "../lib/memoryApi";
import { NoteEditDialog } from "./NoteEditDialog";
import { currentToasts, resetToasts } from "./toastStore";
import { useNoteEdit } from "./useNoteEdit";

afterEach(() => {
  cleanup();
  resetToasts();
  vi.restoreAllMocks();
});

/** A note as the server keeps it: every text it had, and the check of `expected_revision`. */
function server(first: string) {
  const versions = [first];
  const last = () => versions.at(-1) ?? "";
  const put = (body: string) => {
    if (body !== last()) versions.push(body);
  };
  fakeApi({
    "GET /memory/:id": () => ({
      note: { id: 7, body: last(), revision: versions.length },
      versions: [],
    }),
    "PUT /memory/:id": (b: unknown) => {
      const { body, expected_revision: from } = b as {
        body: string;
        expected_revision?: number;
      };
      if (from !== undefined && from !== versions.length)
        return reply(409, { error: "revision conflict" });
      put(body);
      return {};
    },
  });
  return { versions, last, put };
}

const box = () =>
  screen.findByLabelText(t("memory.note.body")) as Promise<HTMLTextAreaElement>;
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

describe("NoteEditDialog", () => {
  it("a note changed while it was edited is not covered: both texts are there to choose from", async () => {
    const note = server("old");
    const closed = vi.fn();
    render(<NoteEditDialog id={7} title="n" onClose={closed} />);
    await waitFor(async () => expect((await box()).value).toBe("old"));
    fireEvent.change(await box(), { target: { value: "mine" } });
    note.put("theirs");
    press(t("memory.save"));
    await screen.findByText(t("memory.conflict.changed"));
    expect(note.last()).toBe("theirs");
    screen.getByText(t("memory.conflict.yours"));
    expect((await box()).value).toBe("mine");
    expect(closed).not.toHaveBeenCalled();
    press(t("memory.conflict.look"));
    expect(
      (
        screen.getByLabelText(
          t("memory.conflict.latest"),
        ) as HTMLTextAreaElement
      ).value,
    ).toBe("theirs");
    press(t("memory.conflict.mine"));
    await waitFor(() => expect(closed).toHaveBeenCalled());
    expect(note.versions).toEqual(["old", "theirs", "mine"]);
  });

  it("a note that cannot be read now is not called missing and opens after retry", async () => {
    vi.spyOn(memoryApi, "note")
      .mockRejectedValueOnce(new ApiError(500, "busy"))
      .mockResolvedValue({ note: { body: "old", revision: 1 } } as never);
    render(<NoteEditDialog id={7} title="n" onClose={vi.fn()} />);
    await screen.findByText(t("memory.note.loadFailed"));
    press(t("common.retry"));
    await waitFor(async () => expect((await box()).value).toBe("old"));
  });
});

describe("useNoteEdit", () => {
  it("retry in the message saves what is typed by then and ends the editing", async () => {
    const note = server("old");
    const update = vi
      .spyOn(memoryApi, "update")
      .mockRejectedValueOnce(new Error("offline"));
    const saved = vi.fn();
    const { result } = renderHook(() => useNoteEdit(7, saved));
    act(() => result.current.start({ body: "old", revision: 1 }));
    act(() => result.current.type("one"));
    await act(() => result.current.save());
    expect(result.current.text).toBe("one");
    act(() => result.current.type("one two"));
    await act(async () => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(saved).toHaveBeenCalledTimes(1));
    expect(update).toHaveBeenCalledTimes(2);
    expect(note.last()).toBe("one two");
    expect(result.current.text).toBeNull();
  });

  // INV-note-3
  it("no text is covered without having been shown, and typed words are saved or still there", async () => {
    const word = fc.constantFrom("a", "b", "c", "d");
    const step = fc.oneof(
      fc.record({ do: fc.constant("type" as const), word }),
      fc.record({ do: fc.constant("other" as const), word }),
      fc.record({
        do: fc.constant("save" as const),
        answer: fc.constantFrom("ok", "lost", "never"),
      }),
    );
    await fc.assert(
      fc.asyncProperty(
        fc.array(step, { minLength: 1, maxLength: 12 }),
        async (steps) => {
          const note = server("start");
          const real = memoryApi.update;
          let answer = "ok";
          const spy = vi
            .spyOn(memoryApi, "update")
            .mockImplementation(async (id, p) => {
              if (answer === "never") throw new Error("offline");
              const r = await real(id, p);
              if (answer === "lost") throw new Error("offline");
              return r;
            });
          const { result, unmount } = renderHook(() =>
            useNoteEdit(7, () => undefined),
          );
          act(() => result.current.start({ body: "start", revision: 1 }));
          let typed = "start";
          const shown = new Set(["start"]);
          for (const s of steps) {
            if (result.current.text === null) break;
            if (s.do === "type") {
              typed = s.word;
              act(() => result.current.type(s.word));
            } else if (s.do === "other") note.put(s.word);
            else {
              const covered = note.last();
              const count = note.versions.length;
              answer = s.answer;
              await act(() => result.current.save());
              if (note.versions.length > count)
                expect([...shown]).toContain(covered);
              // one's own words, saved although the answer was lost
              if (s.answer !== "never" && note.last() === typed)
                shown.add(typed);
              if (result.current.latest !== null)
                shown.add(result.current.latest);
            }
            if (result.current.text === null) expect(note.last()).toBe(typed);
            else expect(result.current.text).toBe(typed);
          }
          unmount();
          spy.mockRestore();
        },
      ),
    );
  });
});
