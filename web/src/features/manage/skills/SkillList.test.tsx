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
import { resetToasts } from "../../../ui/toastStore";
import { SkillList } from "./SkillList";
import { info } from "./skills.testutil";

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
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

/** The library, and nothing in the recently deleted. */
const library = (_b: unknown, _p: unknown, url: URL) => ({
  skills: url.searchParams.get("deleted") === "true" ? [] : skills,
});

const skills = [
  info(1, "pdf"),
  info(2, "xlsx", { source: "github", enabled: false }),
  info(3, "plan", { manual: true }),
];

describe("SkillList", () => {
  // FR-skill-21
  it("lists_name_facts_and_source_and_searches", async () => {
    fakeApi({ "GET /skills": library });
    render(<SkillList />);
    expect(await screen.findByText("pdf")).toBeTruthy();
    expect(screen.getByText(/pdf what for/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("skills.list.search")), {
      target: { value: "xls" },
    });
    expect(screen.queryByText("pdf")).toBeNull();
    expect(screen.getByText("xlsx")).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("skills.list.search")), {
      target: { value: "nothing" },
    });
    expect(screen.getByText(t("skills.list.noMatch"))).toBeTruthy();
  });

  it("a_manual_skill_wears_a_label_and_the_others_do_not", async () => {
    fakeApi({ "GET /skills": library });
    render(<SkillList />);
    await screen.findByText("plan");
    expect(screen.getAllByText(t("skills.list.manual"))).toHaveLength(1);
  });

  // FR-skill-10
  it("the_switch_turns_one_skill_off_and_reloads", async () => {
    const api = fakeApi({
      "GET /skills": library,
      "PUT /skills/:id/enabled": { id: 1, enabled: false },
    });
    render(<SkillList />);
    fireEvent.click(
      await screen.findByRole("switch", {
        name: t("skills.mine.on", { name: "pdf" }),
      }),
    );
    await waitFor(() =>
      expect(api.called("PUT /skills/:id/enabled")).toHaveLength(1),
    );
    expect(api.called("PUT /skills/:id/enabled")[0]?.body).toEqual({
      enabled: false,
    });
  });

  // FR-skill-21
  it("delete_asks_first_and_the_recently_deleted_can_come_back", async () => {
    let gone = false;
    const api = fakeApi({
      "GET /skills": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.get("deleted") === "true"
          ? { skills: gone ? [info(1, "pdf", { deleted_ms: 5 })] : [] }
          : { skills: gone ? [] : skills },
      "DELETE /skills/:id": () => {
        gone = true;
        return { id: 1 };
      },
      "POST /skills/:id/undelete": () => {
        gone = false;
        return { id: 1 };
      },
    });
    render(<SkillList />);
    await screen.findByText("pdf");
    fireEvent.click(
      screen.getAllByRole("button", {
        name: t("common.more"),
      })[0] as HTMLElement,
    );
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("skills.list.delete") }),
    );
    expect(api.called("DELETE /skills/:id")).toHaveLength(0);
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.detail.delete") }),
    );
    await waitFor(() =>
      expect(api.called("DELETE /skills/:id")).toHaveLength(1),
    );
    expect(await screen.findByText(t("skills.list.deleted"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.list.restore") }),
    );
    await waitFor(() =>
      expect(api.called("POST /skills/:id/undelete")).toHaveLength(1),
    );
  });

  it("an_empty_library_offers_to_add", async () => {
    fakeApi({ "GET /skills": { skills: [] } });
    render(<SkillList />);
    expect(await screen.findByText(t("skills.list.empty"))).toBeTruthy();
  });
});
