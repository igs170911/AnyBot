import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { decodeFace, encodeFace, type FaceData } from "../../../../avatar/face";
import { stateName } from "../../../../avatar/names";
import { t } from "../../../../i18n";
import { fakeApi } from "../../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../../ui/toastStore";
import { FaceEditor } from "./FaceEditor";

const START: FaceData = {
  shape: "squircle",
  accessory: null,
  color: "#ffcc00",
  eyes: "dot",
  mouth: "smile",
};

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

function open(face: FaceData = START) {
  const save = vi.fn();
  const close = vi.fn();
  const api = fakeApi({
    "GET /face-presets": { presets: [] },
    "POST /face-presets": (b: unknown) => ({ id: 1, ...(b as object) }),
  });
  render(<FaceEditor face={face} name="Ann" save={save} close={close} />);
  return { save, close, api };
}
const current = (): FaceData =>
  JSON.parse(
    screen.getByTestId("face-preview").getAttribute("data-face") ?? "{}",
  );
const tab = (id: string) =>
  fireEvent.click(
    screen.getByRole("tab", { name: t(`face.tabs.${id}` as never) }),
  );

describe("FaceEditor stage, lock, reroll, styles and sharing", () => {
  it("state_buttons_mark_the_previewed_state", () => {
    open();
    const btn = screen.getByRole("button", { name: stateName("done") });
    fireEvent.click(btn);
    expect(btn.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByTestId("face-preview").getAttribute("data-state")).toBe(
      "done",
    );
  });

  it("a_locked_category_survives_the_dice", () => {
    open();
    tab("color");
    fireEvent.click(
      screen.getByLabelText(
        t("face.lock.lock", { title: t("face.panel.bodyColor") }),
      ),
    );
    expect(
      screen.getByLabelText(
        t("face.lock.unlock", { title: t("face.panel.bodyColor") }),
      ),
    ).toBeTruthy();
    for (let i = 0; i < 5; i++)
      fireEvent.click(screen.getByLabelText(t("face.reroll")));
    expect(current().color).toBe("#ffcc00");
  });

  it("the_dice_changes_an_unlocked_face_and_can_be_undone", () => {
    open();
    const before = JSON.stringify(current());
    fireEvent.click(screen.getByLabelText(t("face.reroll")));
    fireEvent.click(screen.getByLabelText(t("face.undo")));
    expect(JSON.stringify(current())).toBe(before);
  });

  it("save_style_posts_the_current_face_as_a_numbered_style", async () => {
    const { api } = open();
    fireEvent.click(screen.getByRole("button", { name: t("face.saveStyle") }));
    await waitFor(() =>
      expect(api.called("POST /face-presets")).toHaveLength(1),
    );
    expect(api.called("POST /face-presets")[0].body).toMatchObject({
      name: t("facePresets.name", { n: 1 }),
      face: { shape: "squircle", color: "#ffcc00" },
    });
  });

  it("the_share_popover_copies_the_code_applies_a_pasted_one_and_rejects_junk", async () => {
    open();
    const writeText = vi.fn(async () => undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    vi.stubGlobal("isSecureContext", true);
    fireEvent.click(screen.getByLabelText(t("face.share")));
    const pop = within(
      await screen.findByRole("dialog", { name: t("face.share") }),
    );
    const code = (
      pop.getByLabelText(t("face.sharing.code")) as HTMLInputElement
    ).value;
    expect(decodeFace(code)).toMatchObject({
      shape: "squircle",
      color: "#ffcc00",
    });
    fireEvent.click(pop.getByRole("button", { name: t("face.sharing.copy") }));
    expect(await pop.findByText(t("face.sharing.copied"))).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith(code);
    const paste = pop.getByLabelText(t("face.sharing.pasteLabel"));
    fireEvent.change(paste, { target: { value: "garbage" } });
    fireEvent.click(pop.getByRole("button", { name: t("face.sharing.apply") }));
    expect(pop.getByText(t("face.sharing.notCode"))).toBeTruthy();
    fireEvent.change(paste, {
      target: { value: encodeFace({ ...START, shape: "ghost" }) },
    });
    fireEvent.click(pop.getByRole("button", { name: t("face.sharing.apply") }));
    expect(current().shape).toBe("ghost");
    expect(pop.getByText(t("face.sharing.applied"))).toBeTruthy();
  });

  it("saved_styles_can_be_applied_or_deleted_and_escape_closes_the_popover", async () => {
    const { api } = open();
    api.on("GET /face-presets", {
      presets: [{ id: 4, name: "Neon", face: { ...START, shape: "cloud" } }],
    });
    api.on("DELETE /face-presets/:id", {});
    fireEvent.click(screen.getByLabelText(t("face.share")));
    fireEvent.click(
      await screen.findByLabelText(
        t("face.sharing.applyName", { name: "Neon" }),
      ),
    );
    expect(current().shape).toBe("cloud");
    api.on("GET /face-presets", { presets: [] });
    fireEvent.click(
      screen.getByLabelText(t("face.sharing.deleteName", { name: "Neon" })),
    );
    await waitFor(() =>
      expect(api.called("DELETE /face-presets/:id")[0]?.path).toBe(
        "/face-presets/4",
      ),
    );
    expect(await screen.findByText(t("face.sharing.none"))).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: t("face.share") })).toBeNull();
    fireEvent.click(screen.getByLabelText(t("face.share")));
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("dialog", { name: t("face.share") })).toBeNull();
  });
});
