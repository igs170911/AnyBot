import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { api, type InstallCard } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { MarginNotes } from "./MarginNotes";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const proposal = (over: Partial<MarginNote> = {}): MarginNote => ({
  note_id: 12,
  title: "shop 註冊",
  action: "skill_propose",
  version: 2,
  before: 1,
  text: "補上按鈕位置變更的陷阱",
  ...over,
});

const mockCard: InstallCard = {
  id: 12,
  source: "bot",
  source_ref: "1",
  name: "shop 註冊",
  description: "shop.example：註冊時用",
  files: [{ path: "SKILL.md", size: 64, script: false }],
  scripts: 0,
  update: {
    skill_id: 5,
    from: 1,
    to: 2,
    changes: [{ path: "SKILL.md", kind: "changed", lines: ["+ 新陷阱"] }],
  },
  bots: [{ id: 1, name: "小幫手" }],
};

describe("SkillProposeNote", () => {
  // INV-evo-3
  it("opens_the_pending_confirmation_card_and_marks_handled_when_gone", async () => {
    vi.spyOn(api, "pendingSkill").mockResolvedValue(mockCard);
    vi.spyOn(api, "pendingSkillFile").mockResolvedValue({
      path: "SKILL.md",
      text: "---\nname: shop 註冊\ndescription: d\n---\n## 陷阱\n新陷阱",
    });

    render(<MarginNotes items={[proposal()]} />);
    expect(
      screen.getByText(
        t("skills.learned.propose", { name: "shop 註冊", n: 2 }),
      ),
    ).toBeTruthy();

    const reviewBtn = await screen.findByRole("button", {
      name: t("skills.learned.review"),
    });
    fireEvent.click(reviewBtn);
    expect(
      await screen.findByText(
        t("skills.card.titleUpdate", { name: "shop 註冊" }),
      ),
    ).toBeTruthy();

    cleanup();
    vi.spyOn(api, "pendingSkill").mockRejectedValue(new Error("gone"));
    render(<MarginNotes items={[proposal()]} />);
    await waitFor(() =>
      expect(
        screen.getByText(t("skills.learned.reviewed"), { exact: false }),
      ).toBeTruthy(),
    );
  });
});
