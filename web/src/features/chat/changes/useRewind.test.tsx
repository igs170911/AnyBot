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
import type { Rewound } from "../../../lib/api/changes";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { currentToasts, dismissToast } from "../../../ui/toastStore";
import { useRewind } from "./useRewind";

afterEach(() => {
  cleanup();
  for (const x of currentToasts()) dismissToast(x.id);
  vi.unstubAllGlobals();
});

const PLAN = "GET /threads/:id/rewind/:seq";
const GO = "POST /threads/:id/rewind";
const UNDO = "POST /threads/:id/rewind/undo";
const did = (over: Partial<Rewound> = {}): Rewound => ({
  files: ["a.ts"],
  yours: [],
  event: 9,
  ...over,
});

function Chat({ back }: { back: (text: string) => void }) {
  const { rewind, dialog } = useRewind(3, back);
  return (
    <>
      <button type="button" onClick={() => rewind(7, "修好它")}>
        go
      </button>
      {dialog}
    </>
  );
}
const press = () => {
  const back = vi.fn();
  render(<Chat back={back} />);
  fireEvent.click(screen.getByText("go"));
  return back;
};
const said = (text: string) =>
  waitFor(() => expect(currentToasts()[0]?.text).toBe(text));

describe("useRewind", () => {
  it("what only the Bot changed goes back at once, and can be undone", async () => {
    const api = fakeApi({ [PLAN]: did(), [GO]: did(), [UNDO]: did() });
    const back = press();
    await said(t("changes.rewound", { n: 1 }));
    expect(api.called(GO)[0]?.body).toEqual({ seq: 7, also: [] });
    expect(back).toHaveBeenCalledWith("修好它");
    act(() => currentToasts()[0]?.undo?.());
    await said(t("changes.undone"));
    expect(api.called(UNDO)[0]?.body).toEqual({ event: 9 });
  });

  it("files the person changed are asked about first, and none is ticked", async () => {
    const plan = did({ yours: ["mine.ts", "both.ts"] });
    const api = fakeApi({ [PLAN]: plan, [GO]: did() });
    press();
    const tick = await screen.findByLabelText("both.ts");
    expect(api.called(GO)).toHaveLength(0);
    expect(
      screen
        .getAllByRole<HTMLInputElement>("checkbox")
        .some((box) => box.checked),
    ).toBe(false);
    fireEvent.click(tick);
    fireEvent.click(screen.getByText(t("changes.rewindGo")));
    await said(t("changes.rewound", { n: 1 }));
    expect(api.called(GO)[0]?.body).toEqual({ seq: 7, also: ["both.ts"] });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("only the person's files differ: nothing to do until one is ticked", async () => {
    fakeApi({ [PLAN]: did({ files: [], yours: ["mine.ts"] }) });
    press();
    const go = await screen.findByText(t("changes.rewindGo"));
    expect((go as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByLabelText("mine.ts"));
    expect((go as HTMLButtonElement).disabled).toBe(false);
  });

  it("says when nothing changed, and why it could not", async () => {
    const api = fakeApi({ [PLAN]: did({ files: [], event: null }) });
    const back = press();
    await said(t("changes.rewindSame"));
    api.on(PLAN, () => reply(409, { error: "x", code: "project_busy" }));
    fireEvent.click(screen.getByText("go"));
    await said(
      t("changes.rewindFailed", { why: t("err.project_busy" as never) }),
    );
    expect(back).not.toHaveBeenCalled();
  });
});
