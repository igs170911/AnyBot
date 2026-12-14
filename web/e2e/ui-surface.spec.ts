import fs from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login } from "./helpers";

test("ui_surface_renders_in_chat_filters_locally_and_survives_reload", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);

  const botRes = await context.request.post("/api/bots", {
    data: { name: "UI Surface E2E Bot" },
  });
  expect(botRes.ok()).toBe(true);
  const bot = (await botRes.json()) as { id: number };

  try {
    const threadRes = await context.request.get(`/api/bots/${bot.id}/thread`);
    expect(threadRes.ok()).toBe(true);
    const thread = (await threadRes.json()) as { id: number };

    const spec = {
      schema_version: 1,
      surface_id: "e2e-plans",
      revision: 1,
      title: "Plans Comparison",
      fallback_text: "Plan A 120, Plan B 180, Plan C 150",
      root: "root",
      nodes: [
        {
          id: "root",
          type: "stack",
          children: ["tbl", "calc", "pick", "extras"],
        },
        {
          id: "extras",
          type: "checklist",
          props: { items: ["Breakfast"], action_id: "add_extra" },
        },
        {
          id: "tbl",
          type: "table",
          props: {
            data_ref: "plans",
            columns: ["Plan", "Monthly"],
          },
        },
        {
          id: "calc",
          type: "calculator",
          props: {
            formula: "loan_payment",
            defaults: { principal: 1710000, months: 84, annual_rate_pct: 2.5 },
          },
        },
        {
          id: "pick",
          type: "choice",
          props: {
            options: ["Plan A", "Plan B"],
            action_id: "choose_plan",
          },
        },
      ],
      data: {
        plans: [
          { Plan: "Plan A", Monthly: 120 },
          { Plan: "Plan B", Monthly: 180 },
          { Plan: "Plan C", Monthly: 150 },
        ],
      },
      actions: [
        { id: "add_extra", kind: "persist_state", label: "Extras" },
        { id: "choose_plan", kind: "persist_state", label: "Choose Plan" },
      ],
    };

    const up = await context.request.post(
      `/api/threads/${thread.id}/surfaces`,
      { data: spec },
    );
    expect(up.ok()).toBe(true);

    await page.goto(`/#/chat/${bot.id}`);
    const surface = page.getByTestId("ui-surface-e2e-plans");
    await expect(surface).toBeVisible();
    await expect(surface.getByText("Plans Comparison")).toBeVisible();
    await expect(surface.getByRole("cell", { name: "Plan B" })).toBeVisible();

    // Local table filtering and calculator edits must emit zero model/API calls.
    let apiCalls = 0;
    page.on("request", (req) => {
      if (req.url().includes("/api/")) apiCalls += 1;
    });
    await expect(surface.getByTestId("calc-result")).toHaveText(/^\d+\.\d{2}$/);
    await surface
      .getByRole("spinbutton", { name: /年利率|Annual rate/ })
      .fill("0");
    await expect(surface.getByTestId("calc-result")).toHaveText("20357.14");
    const filterInput = surface.getByRole("searchbox").first();
    await filterInput.fill("Plan B");
    await expect(surface.getByRole("cell", { name: "Plan B" })).toBeVisible();
    await expect(surface.getByRole("cell", { name: "Plan A" })).toHaveCount(0);
    expect(apiCalls).toBe(0);

    // Click choice action -> persists ui.action.recorded via API.
    const actionWait = page.waitForResponse(
      (res) =>
        res
          .url()
          .includes(`/api/threads/${thread.id}/surfaces/e2e-plans/actions`) &&
        res.status() === 200,
    );
    await surface.getByRole("button", { name: "Plan A" }).click();
    await actionWait;
    const selected = surface.getByRole("button", { name: "Plan A" });
    await expect(selected).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".empty-chat")).toBeHidden();

    const breakfast = surface.getByRole("checkbox", { name: "Breakfast" });
    await breakfast.click();
    await expect(breakfast).toBeChecked();
    await expect(selected).toHaveAttribute("aria-pressed", "true");
    const screensDir = path.resolve("../target/screens");
    fs.mkdirSync(screensDir, { recursive: true });
    await page.screenshot({ path: path.join(screensDir, "ui-surface.png") });

    // Snapshot parity across full page reload.
    await page.reload();
    await expect(breakfast).toBeChecked();
    await expect(selected).toHaveAttribute("aria-pressed", "true");
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(surface).toBeVisible();
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(390);
    await page.screenshot({
      path: path.join(screensDir, "ui-surface-phone.png"),
    });

    const chart = await context.request.post(
      `/api/threads/${thread.id}/surfaces`,
      {
        data: {
          ...spec,
          surface_id: "chart-prices",
          title: "Monthly",
          actions: [],
          nodes: [
            {
              id: "root",
              type: "chart",
              props: {
                data_ref: "/values",
                labels: ["Plan A", "Plan B", "Plan C"],
              },
            },
          ],
          data: { values: [120, 180, 150] },
        },
      },
    );
    expect(chart.ok()).toBe(true);
    const plot = page.getByTestId("ui-surface-chart-prices");
    await expect(plot.locator("canvas")).toBeVisible();
    await plot.screenshot({
      path: path.join(screensDir, "ui-surface-chart.png"),
    });
    await expect(page.getByTestId("ui-surface-e2e-plans")).toBeVisible();
  } finally {
    await context.request.delete(`/api/bots/${bot.id}`);
  }
});
