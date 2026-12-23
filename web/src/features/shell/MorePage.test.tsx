import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { MANAGE_PLACES, PAGES } from "../../lib/places";
import { MorePage } from "./MorePage";
import { PhoneTabs } from "./PhoneTabs";

afterEach(cleanup);

it("between them the tabs and 更多 lead to every page of the site", () => {
  fakeApi({});
  render(
    <>
      <MorePage />
      <PhoneTabs on="more" />
    </>,
  );
  const hrefs = screen
    .getAllByRole("link")
    .map((a) => a.getAttribute("href") ?? "");
  for (const p of [...PAGES, ...MANAGE_PLACES]) expect(hrefs).toContain(p.href);
  // and none twice
  expect(new Set(hrefs).size).toBe(hrefs.length);
});
