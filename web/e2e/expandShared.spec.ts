import { test } from "@playwright/test";
import {
  designPopoverCases,
  memoryMapCases,
  wideDrawerCases,
} from "./expandUi";
import { login } from "./helpers";

/** 全部展開 (see expand.spec.ts): the shared pieces on `#/design`, and the memory map's settings. */

for (const [tag, size] of [
  ["desktop", { width: 1440, height: 900 }],
  ["phone", { width: 390, height: 844 }],
] as const) {
  test(`expand_shared_ui_${tag}`, async ({ page, context }) => {
    await login(context);
    await page.setViewportSize(size);
    await designPopoverCases(page, tag);
    await wideDrawerCases(page, tag);
    await memoryMapCases(page, tag);
  });
}
