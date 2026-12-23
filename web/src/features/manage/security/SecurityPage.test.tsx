import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { SecurityPage } from "./SecurityPage";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.location.hash = "";
});

const key = (id: number, name: string, used: string) => ({
  id,
  kind: "service_key",
  name,
  env_name: null,
  hint: "",
  meta: {},
  bots: [],
  created_ms: 0,
  updated_ms: 0,
  last_used: null,
  used_by: [`@i18n:{"code":"${used}","params":{"name":"OpenAI"}}`],
});

function setup(secrets: unknown[]) {
  return fakeApi({
    "GET /secrets": { secrets, locked: null, recovery_acknowledged: false },
    "GET /bots": { bots: [] },
    "GET /gate/rules": { rules: [] },
  });
}

describe("SecurityPage", () => {
  it("opens on the secrets; the rules and the browser are tabs with an address", async () => {
    setup([]);
    const page = render(<SecurityPage />);
    expect(await screen.findByText(t("security.recovery.title"))).toBeTruthy();
    expect(screen.queryByText(t("gate.rules.templateTitle"))).toBeNull();
    fireEvent.click(screen.getByLabelText(t("security.pages.rules")));
    expect(window.location.hash).toBe("#/manage/security/rules");
    page.rerender(<SecurityPage sub="rules" />);
    expect(await screen.findByText(t("gate.rules.templateTitle"))).toBeTruthy();
    expect(screen.queryByText(t("security.recovery.title"))).toBeNull();
    fireEvent.click(screen.getByLabelText(t("security.pages.secrets")));
    expect(window.location.hash).toBe("#/manage/security");
  });

  it("keys AnyBot made for itself are not listed; with none of the person's own there is nothing to search", async () => {
    setup([
      key(1, "https-Site-key", "used_by_https"),
      key(2, "push-vapid", "used_by_push"),
    ]);
    render(<SecurityPage />);
    expect(await screen.findByText(t("security.recovery.title"))).toBeTruthy();
    expect(screen.queryByText("https-Site-key")).toBeNull();
    expect(screen.queryByText("push-vapid")).toBeNull();
    expect(screen.queryByLabelText(t("security.card.search"))).toBeNull();
  });

  it("a service's key is listed, with the search box", async () => {
    setup([
      key(1, "https-Site-key", "used_by_https"),
      key(3, "openai-key", "used_by_service"),
    ]);
    render(<SecurityPage />);
    expect(await screen.findByText("openai-key")).toBeTruthy();
    expect(screen.queryByText("https-Site-key")).toBeNull();
    expect(screen.getByLabelText(t("security.card.search"))).toBeTruthy();
  });
});
