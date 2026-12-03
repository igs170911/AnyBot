import { expect, type Page } from "@playwright/test";
import { dismiss, expand, menu } from "./expandHelpers";
import { skillMd, zipOf } from "./skillsHelpers";

/** 全部展開 for 管理 › 技能: the source filter, a row's ⋯ menu, the confirm card and the diff dialog. */
export async function skillsCases(page: Page, tag: string) {
  await page.goto("/#/manage/skills");
  // on a phone the filter's selects fold behind 篩選
  const fold = page.getByRole("button", { name: "篩選" });
  if (await fold.isVisible()) await fold.click();
  const source = page.getByRole("button", { name: "來源" });
  await source.click();
  await expand(
    page,
    `${tag}-skills-source`,
    page.getByRole("listbox", { name: "來源" }),
    source,
  );
  await page.keyboard.press("Escape");

  const more = page
    .locator(".ui-list-row")
    .first()
    .getByRole("button", { name: "更多" });
  await more.scrollIntoViewIfNeeded();
  await more.click();
  await expand(page, `${tag}-skills-row-menu`, menu(page), more);
  await dismiss(page, menu(page));

  await page.goto("/#/manage/skills/add");
  await page
    .locator('input[type="file"]')
    .first()
    .setInputFiles({
      name: `x${tag}.zip`,
      mimeType: "application/zip",
      buffer: zipOf({
        "SKILL.md": skillMd(`展開${tag}`, "展開", "一\n二\n三"),
        "scripts/run.py": "print(1)",
      }),
    });
  const card = page.getByRole("dialog", { name: `展開${tag}` });
  await expand(page, `${tag}-skill-card`, card);
  await card.getByRole("button", { name: /檔案/ }).click();
  await expand(page, `${tag}-skill-card-files`, card);
  await card.getByRole("button", { name: "取消" }).click();
  await expect(card).toHaveCount(0);
}
