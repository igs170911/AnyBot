import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { SetupFlow } from "./SetupFlow";
import { StepBot } from "./StepBot";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const face = { shape: "blob", color: "#c06244" };
const TPL = {
  templates: [
    { id: "blank", label: "Blank", description: "", face },
    { id: "coder", label: "Coder", description: "", face },
  ],
};

describe("StepBot", () => {
  it("creates the chosen template under the typed name, gives it a model, then finishes", async () => {
    const api = fakeApi({
      "GET /bot-templates": TPL,
      "POST /bots": { id: 5 },
      "GET /providers": {
        providers: [
          { id: 2, models: [] },
          { id: 3, models: ["m1", "m2"] },
        ],
      },
      "PUT /bots/:id/models": { ok: true },
    });
    const finished = vi.fn();
    render(<StepBot back={() => {}} finished={finished} />);
    fireEvent.click(await screen.findByRole("button", { name: /Coder/ }));
    const input = screen.getByRole("textbox") as HTMLInputElement;
    expect(input.value).toBe("Coder");
    fireEvent.change(input, { target: { value: "  Helper " } });
    fireEvent.click(screen.getByRole("button", { name: t("setup.startChat") }));
    await waitFor(() => expect(finished).toHaveBeenCalledWith(5));
    expect(api.called("POST /bots")[0].body).toMatchObject({
      name: "Helper",
      template: "coder",
    });
    expect(api.called("PUT /bots/:id/models")[0].body).toEqual({
      main: { provider_id: 3, model: "m1", thinking: "auto" },
      fallbacks: [],
    });
  });

  it("the first Bot is ready to be started as it is, and looks like the one on the tile", async () => {
    const api = fakeApi({
      "GET /bot-templates": TPL,
      "POST /bots": { id: 5 },
      "GET /providers": { providers: [] },
      "PUT /bots/:id": { id: 5 },
    });
    const finished = vi.fn();
    render(<StepBot back={() => {}} finished={finished} />);
    await screen.findByRole("button", { name: new RegExp(t("setup.anyName")) });
    fireEvent.click(screen.getByRole("button", { name: t("setup.startChat") }));
    await waitFor(() => expect(finished).toHaveBeenCalledWith(5));
    expect(api.called("POST /bots")[0].body).toMatchObject({
      name: t("setup.anyName"),
      template: "blank",
    });
    expect(api.called("PUT /bots/:id")[0].body).toEqual({
      face,
      description: t("setup.anyDesc"),
    });
  });

  it("shows the error when creating fails and does not finish", async () => {
    fakeApi({
      "GET /bot-templates": TPL,
      "POST /bots": () => reply(500, { error: "no" }),
    });
    const finished = vi.fn();
    render(<StepBot back={() => {}} finished={finished} />);
    await screen.findByRole("button", { name: new RegExp(t("setup.anyName")) });
    fireEvent.click(screen.getByRole("button", { name: t("setup.startChat") }));
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).toBeTruthy(),
    );
    expect(finished).not.toHaveBeenCalled();
  });

  it("an empty name disables start; failing templates show a message", async () => {
    fakeApi({});
    render(<StepBot back={() => {}} finished={() => {}} />);
    await screen.findByText(t("setup.templatesFailed"));
    expect(
      (
        screen.getByRole("button", {
          name: t("setup.startChat"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });
});

describe("SetupFlow", () => {
  it("steps forward to the bot step and back again", async () => {
    fakeApi({
      "GET /providers": { providers: [{ id: 1, name: "S", models: [] }] },
      "GET /providers/templates": { templates: [], agents: [] },
      "POST /setup/ollama-scan": { urls: [] },
      "GET /bot-templates": TPL,
    });
    render(<SetupFlow step={2} passwordStep={<p>pw</p>} finished={() => {}} />);
    await screen.findByText(t("setup.haveService", { name: "S" }));
    fireEvent.click(screen.getByRole("button", { name: t("setup.next") }));
    await screen.findByRole("button", { name: new RegExp(t("setup.anyName")) });
    fireEvent.click(screen.getByRole("button", { name: t("setup.back") }));
    await screen.findByText(t("setup.haveService", { name: "S" }));
  });

  it("step 1 shows the password form it was given", () => {
    fakeApi({});
    render(
      <SetupFlow step={1} passwordStep={<p>pw form</p>} finished={() => {}} />,
    );
    expect(screen.getByText("pw form")).toBeTruthy();
    expect(
      screen.getByRole("img", { name: t("setup.stepOf", { step: 1 }) }),
    ).toBeTruthy();
  });
});
