import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { pickOption, stubBrowser } from "../../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { AddSkill } from "./AddSkill";
import { SkillDetailPage } from "./SkillDetailPage";
import { SkillList } from "./SkillList";
import { card, detail, info } from "./skills.testutil";

beforeEach(() => {
  stubBrowser();
  window.location.hash = "#/manage/skills";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

/** A library of two skills, which changes as the pages ask. */
function library(extra: Record<string, unknown> = {}) {
  let skills = [info(7, "xlsx"), info(8, "pdf", { source: "github", uses: 0 })];
  let gone: typeof skills = [];
  const at = (p: Record<string, string>) => Number(p.id);
  return fakeApi({
    "GET /skills": (_b: unknown, _p: unknown, url: URL) => ({
      skills: url.searchParams.get("deleted") === "true" ? gone : skills,
    }),
    "GET /skills/:id": (_b: unknown, p: Record<string, string>) =>
      detail({ skill: skills.find((s) => s.id === at(p)) }),
    "GET /skills/:id/file": { path: "SKILL.md", text: "---\nname: xlsx\n---" },
    "GET /bots": { bots: [] },
    "GET /mcp": { servers: [] },
    "PUT /skills/:id/enabled": (b: unknown, p: Record<string, string>) => {
      skills = skills.map((s) =>
        s.id === at(p) ? { ...s, ...(b as { enabled: boolean }) } : s,
      );
      return { id: at(p) };
    },
    "DELETE /skills/:id": (_b: unknown, p: Record<string, string>) => {
      gone = skills.filter((s) => s.id === at(p));
      skills = skills.filter((s) => s.id !== at(p));
      return { id: at(p) };
    },
    "POST /skills/:id/undelete": () => {
      skills = [...gone, ...skills];
      gone = [];
      return { id: 7 };
    },
    ...extra,
  });
}

const on = (name: string) => t("skills.mine.on", { name });
const off = (name: string) => t("skills.mine.off", { name });
const more = async (label: string) => {
  fireEvent.click(
    (await screen.findAllByRole("button", { name: t("common.more") }))[0],
  );
  fireEvent.click(screen.getByRole("menuitem", { name: label }));
};
const confirmDelete = () =>
  fireEvent.click(
    screen.getByRole("button", { name: t("skills.detail.delete") }),
  );

describe("one skill's page", () => {
  // FR-skill-10
  it("switches the skill off and on, and shows how it is now", async () => {
    const api = library();
    render(<SkillDetailPage id={7} />);
    fireEvent.click(await screen.findByRole("switch", { name: on("xlsx") }));
    fireEvent.click(await screen.findByRole("switch", { name: off("xlsx") }));
    await screen.findByRole("switch", { name: on("xlsx") });
    expect(api.called("PUT /skills/:id/enabled").map((c) => c.body)).toEqual([
      { enabled: false },
      { enabled: true },
    ]);
  });

  it("says why it could not be switched, and stays as it was", async () => {
    library({ "PUT /skills/:id/enabled": () => reply(500, { error: "壞了" }) });
    render(<SkillDetailPage id={7} />);
    fireEvent.click(await screen.findByRole("switch", { name: on("xlsx") }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(screen.getByRole("switch", { name: on("xlsx") })).toBeTruthy();
  });

  // FR-skill-21
  it("asks before deleting, goes back to the list, and 復原 brings it back", async () => {
    const api = library();
    window.location.hash = "#/manage/skills/7";
    render(<SkillDetailPage id={7} />);
    await more(t("skills.detail.delete"));
    expect(api.called("DELETE /skills/:id")).toEqual([]);
    confirmDelete();
    await waitFor(() => expect(window.location.hash).toBe("#/manage/skills"));
    expect(api.called("DELETE /skills/:id")[0].path).toBe("/skills/7");
    currentToasts()[0].undo?.();
    await waitFor(() =>
      expect(api.called("POST /skills/:id/undelete")).toHaveLength(1),
    );
  });

  it("stays on the page when it could not be deleted", async () => {
    library({ "DELETE /skills/:id": () => reply(500, { error: "壞了" }) });
    window.location.hash = "#/manage/skills/7";
    render(<SkillDetailPage id={7} />);
    await more(t("skills.detail.delete"));
    confirmDelete();
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(currentToasts()[0].undo).toBeUndefined();
    expect(window.location.hash).toBe("#/manage/skills/7");
  });
});

describe("the list of skills", () => {
  it("shows only the skills from one source", async () => {
    library();
    render(<SkillList />);
    await screen.findByText("xlsx");
    pickOption(t("skills.list.source"), "GitHub");
    expect(screen.queryByText("xlsx")).toBeNull();
    expect(screen.getByText("pdf")).toBeTruthy();
    expect(screen.getByText(/pdf what for/).textContent).toContain(
      t("skills.list.unused"),
    );
  });

  it("opens a skill to edit it, and the page to add one", async () => {
    library();
    render(<SkillList />);
    await screen.findByText("xlsx");
    fireEvent.click(
      screen.getAllByRole("button", { name: t("skills.list.edit") })[1],
    );
    expect(window.location.hash).toBe("#/manage/skills/8");
    fireEvent.click(
      screen.getAllByRole("button", { name: t("skills.list.add") })[0],
    );
    expect(window.location.hash).toBe("#/manage/skills/add");
  });

  it("brings a skill deleted by mistake back with 復原", async () => {
    library();
    render(<SkillList />);
    await more(t("skills.list.delete"));
    confirmDelete();
    await waitFor(() =>
      expect(screen.queryByRole("switch", { name: on("xlsx") })).toBeNull(),
    );
    currentToasts()[0].undo?.();
    await screen.findByRole("switch", { name: on("xlsx") });
    expect(screen.queryByText(t("skills.list.deleted"))).toBeNull();
  });

  it("says why a switch or a restore was refused, and that the list could not be read", async () => {
    library({
      "PUT /skills/:id/enabled": () => reply(500, { error: "壞了" }),
      "POST /skills/:id/undelete": () => reply(500, { error: "壞了" }),
    });
    render(<SkillList />);
    fireEvent.click(await screen.findByRole("switch", { name: on("pdf") }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    resetToasts();
    await more(t("skills.list.delete"));
    confirmDelete();
    const back = { name: t("skills.list.restore") };
    fireEvent.click(await screen.findByRole("button", back));
    await waitFor(() => expect(currentToasts().at(-1)?.undo).toBeUndefined());
    expect(screen.getByRole("button", back)).toBeTruthy();
    cleanup();
    library({ "GET /skills": () => reply(500, { error: "壞了" }) });
    render(<SkillList />);
    await screen.findByRole("alert");
    library();
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("xlsx")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("adding a skill", () => {
  const market = (state: string) => ({
    skills: [
      {
        key: "b1",
        name: "news",
        description: "d",
        kind: "builtin",
        reference: "news",
        state,
        skill_id: null,
      },
    ],
  });
  const input = (label: string) =>
    screen.getByLabelText(label, { selector: "input" });

  // FR-skill-6
  it("sends the picked folder with the path of every file, and shows the card", async () => {
    const api = fakeApi({
      "GET /skills/market": { skills: [] },
      "POST /skills/pending/folder": card({ name: "報表" }),
    });
    render(<AddSkill />);
    const file = new File(["hi"], "SKILL.md");
    Object.defineProperty(file, "webkitRelativePath", {
      value: "report/SKILL.md",
    });
    fireEvent.change(input(t("skills.add.folder")), {
      target: { files: [file] },
    });
    expect(
      await screen.findByText(t("skills.card.titleNew", { name: "報表" })),
    ).toBeTruthy();
    expect(api.called("POST /skills/pending/folder")[0].body).toEqual({
      files: [{ path: "report/SKILL.md", data: btoa("hi") }],
    });
  });

  it("says so when the picked folder is empty", async () => {
    const api = fakeApi({ "GET /skills/market": { skills: [] } });
    render(<AddSkill />);
    fireEvent.change(input(t("skills.add.folder")), { target: { files: [] } });
    expect(currentToasts()[0].text).toContain(t("skills.add.noneSelected"));
    expect(api.called("POST /skills/pending/folder")).toEqual([]);
  });

  // FR-skill-7
  it("looks at an address that was pasted in, without the spaces around it", async () => {
    const api = fakeApi({
      "GET /skills/market": { skills: [] },
      "POST /skills/pending/github": card({ name: "報表" }),
    });
    render(<AddSkill />);
    const go = screen.getByRole("button", { name: t("skills.add.install") });
    const address = screen.getByRole("textbox", {
      name: t("skills.add.remoteLabel"),
    });
    fireEvent.change(address, { target: { value: "   " } });
    expect((go as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(address, { target: { value: " a/b/report " } });
    fireEvent.click(go);
    expect(
      await screen.findByText(t("skills.card.titleNew", { name: "報表" })),
    ).toBeTruthy();
    expect(api.called("POST /skills/pending/github")[0].body).toEqual({
      source: "a/b/report",
    });
  });

  // FR-skill-8
  it("looks for newer versions in the market, and says when it cannot", async () => {
    const api = fakeApi({
      "GET /skills/market": market("added"),
      "POST /skills/market/refresh": market("update"),
    });
    render(<AddSkill />);
    const refresh = { name: t("skills.add.refresh") };
    fireEvent.click(await screen.findByRole("button", refresh));
    await screen.findByRole("button", { name: t("skills.add.update") });
    expect(currentToasts()[0].text).toContain(t("skills.add.refreshed"));
    resetToasts();
    api.on("POST /skills/market/refresh", () => reply(500, { error: "壞了" }));
    fireEvent.click(screen.getByRole("button", refresh));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(screen.getByText("news")).toBeTruthy(); // what was there stays
  });

  it("offers to read the market again when it could not be read", async () => {
    const api = fakeApi({ "GET /skills/market": () => reply(500, {}) });
    render(<AddSkill />);
    expect(await screen.findByText(t("skills.add.marketFailed"))).toBeTruthy();
    api.on("GET /skills/market", market("new"));
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("news")).toBeTruthy();
    expect(screen.queryByText(t("skills.add.marketFailed"))).toBeNull();
  });
});
