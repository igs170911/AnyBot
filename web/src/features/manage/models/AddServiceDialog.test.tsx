import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { AddServiceDialog } from "./AddServiceDialog";

afterEach(cleanup);

const TEMPLATES = {
  templates: [
    {
      name: "OpenAI",
      protocol: "openai",
      base_url: "https://api.openai.com/v1",
    },
    { name: "custom", protocol: "openai", base_url: "" },
  ],
  agents: [
    {
      kind: "claude",
      name: "Claude Code",
      command: "claude-acp",
      program: "claude",
      login: "claude login",
      downloads: true,
      installed: true,
    },
    {
      kind: "gone",
      name: "Gone Agent",
      command: "gone",
      program: "gone",
      login: "gone login",
      downloads: false,
      installed: false,
    },
  ],
};

const fill = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("AddServiceDialog api way", () => {
  // FR-prov-2
  it("picking_a_template_fills_name_and_address_then_add_posts_and_tests", async () => {
    const api = fakeApi({
      "GET /providers/templates": TEMPLATES,
      "POST /providers/test": { ok: true, models: ["a"] },
      "POST /providers": { id: 9 },
      "POST /providers/:id/test": { ok: true, models: [] },
    });
    const onAdded = vi.fn();
    render(<AddServiceDialog onClose={vi.fn()} onAdded={onAdded} />);
    fireEvent.click(await screen.findByLabelText("OpenAI"));
    expect(
      (screen.getByLabelText(t("models.add.name")) as HTMLInputElement).value,
    ).toBe("OpenAI");
    expect(
      (screen.getByLabelText(t("models.add.url")) as HTMLInputElement).value,
    ).toBe("https://api.openai.com/v1");
    fill(t("models.key.label"), "sk-1");
    fireEvent.click(
      screen.getByRole("button", { name: t("models.add.submit") }),
    );
    await waitFor(() => expect(onAdded).toHaveBeenCalled());
    expect(api.called("POST /providers")[0].body).toEqual({
      name: "OpenAI",
      protocol: "openai",
      base_url: "https://api.openai.com/v1",
      key: "sk-1",
    });
    expect(api.called("POST /providers/:id/test")[0].path).toBe(
      "/providers/9/test",
    );
  });

  it("choosing_custom_clears_the_name_and_add_stays_off_until_filled", async () => {
    fakeApi({ "GET /providers/templates": TEMPLATES });
    render(<AddServiceDialog onClose={vi.fn()} onAdded={vi.fn()} />);
    fireEvent.click(await screen.findByLabelText("OpenAI"));
    fireEvent.click(screen.getByLabelText(t("models.add.custom")));
    const submit = screen.getByRole("button", {
      name: t("models.add.submit"),
    }) as HTMLButtonElement;
    expect(submit.disabled).toBe(true);
  });

  it("an_address_that_does_not_answer_is_not_added_until_asked_again", async () => {
    const api = fakeApi({
      "GET /providers/templates": TEMPLATES,
      "POST /providers/test": {
        ok: false,
        error: {
          kind: "unreachable",
          message: '@i18n:{"code":"kind_unreachable","params":{}}',
        },
      },
      "POST /providers": { id: 9 },
      "POST /providers/:id/test": { ok: true, models: [] },
    });
    const onAdded = vi.fn();
    render(<AddServiceDialog onClose={vi.fn()} onAdded={onAdded} />);
    await screen.findByLabelText("OpenAI");
    fill(t("models.add.name"), "n");
    fill(t("models.add.url"), "http://x:1/v1");
    fireEvent.click(
      screen.getByRole("button", { name: t("models.add.submit") }),
    );
    expect(await screen.findByText(t("err.kind_unreachable"))).toBeTruthy();
    expect(api.called("POST /providers/test")[0].body).toMatchObject({
      base_url: "http://x:1/v1",
    });
    expect(api.called("POST /providers")).toHaveLength(0);

    // another address is tried again from the start
    fill(t("models.add.url"), "http://y:1/v1");
    expect(screen.queryByText(t("err.kind_unreachable"))).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("models.add.submit") }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: t("models.add.anyway") }),
    );
    await waitFor(() => expect(onAdded).toHaveBeenCalled());
    expect(api.called("POST /providers/test")).toHaveLength(2);
    expect(api.called("POST /providers")).toHaveLength(1);
  });

  it("a_rejected_add_keeps_the_dialog_with_the_message", async () => {
    fakeApi({
      "GET /providers/templates": TEMPLATES,
      "POST /providers/test": { ok: true, models: [] },
      "POST /providers": () => reply(400, { error: "dup name" }),
    });
    const onAdded = vi.fn();
    render(<AddServiceDialog onClose={vi.fn()} onAdded={onAdded} />);
    await screen.findByLabelText("OpenAI");
    fill(t("models.add.name"), "n");
    fill(t("models.add.url"), "http://x");
    fireEvent.click(
      screen.getByRole("button", { name: t("models.add.submit") }),
    );
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).not.toBeNull(),
    );
    expect(onAdded).not.toHaveBeenCalled();
  });

  it("a_failed_template_load_and_a_failed_try_are_reported", async () => {
    const api = fakeApi({
      "GET /providers/templates": () => reply(500, {}),
      "POST /providers/test": () => reply(500, {}),
    });
    render(<AddServiceDialog onClose={vi.fn()} onAdded={vi.fn()} />);
    await screen.findByText(t("models.add.templatesFailed"));
    fill(t("models.add.name"), "n");
    fill(t("models.add.url"), "http://x");
    fireEvent.click(
      screen.getByRole("button", { name: t("models.add.submit") }),
    );
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")?.textContent).not.toBe(
        t("models.add.templatesFailed"),
      ),
    );
    expect(document.querySelector(".msg.bad")).not.toBeNull();
    expect(api.called("POST /providers")).toHaveLength(0);
  });

  it("cancel_calls_onClose", async () => {
    fakeApi({ "GET /providers/templates": TEMPLATES });
    const onClose = vi.fn();
    render(<AddServiceDialog onClose={onClose} onAdded={vi.fn()} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("common.cancel") }),
    );
    expect(onClose).toHaveBeenCalled();
  });
});

describe("AddServiceDialog agent way", () => {
  async function openAgents() {
    const api = fakeApi({
      "GET /providers/templates": TEMPLATES,
      "POST /providers": { id: 5 },
      "POST /providers/:id/test": {
        state: "ok",
        level: "B",
        agent: "x",
        message: "",
      },
    });
    const onAdded = vi.fn();
    render(<AddServiceDialog onClose={vi.fn()} onAdded={onAdded} />);
    fireEvent.click(await screen.findByLabelText(t("models.agent.title")));
    await screen.findByText("Claude Code");
    return { api, onAdded };
  }

  it("the_card_button_adds_with_the_default_command_and_tests_it", async () => {
    const { api, onAdded } = await openAgents();
    const adds = screen.getAllByRole("button", { name: t("ui.agent.add") });
    expect((adds[1] as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(adds[0]);
    expect(await screen.findByText(t("ui.agent.ok"))).toBeTruthy();
    expect(api.called("POST /providers")[0].body).toEqual({
      mode: "agent",
      agent_kind: "claude",
    });
    fireEvent.click(screen.getByRole("button", { name: t("common.done") }));
    expect(onAdded).toHaveBeenCalled();
  });

  it("editing_the_launch_command_sends_it_with_the_form_button", async () => {
    const { api } = await openAgents();
    fireEvent.click(screen.getByText("Claude Code"));
    fireEvent.click(
      screen.getByRole("button", { name: t("models.agent.advanced") }),
    );
    const launch = screen.getByLabelText(
      t("models.agent.launch"),
    ) as HTMLInputElement;
    expect(launch.value).toBe("claude-acp");
    fireEvent.change(launch, { target: { value: "my-claude" } });
    fireEvent.click(
      screen.getByRole("button", { name: t("models.agent.addAndTest") }),
    );
    await waitFor(() =>
      expect(api.called("POST /providers")[0]?.body).toEqual({
        mode: "agent",
        agent_kind: "claude",
        launch: "my-claude",
      }),
    );
  });

  it("a_rejected_agent_add_shows_the_message", async () => {
    const { api } = await openAgents();
    api.on("POST /providers", () => reply(400, { error: "no such agent" }));
    fireEvent.click(
      screen.getAllByRole("button", { name: t("ui.agent.add") })[0],
    );
    await waitFor(() =>
      expect(document.querySelector(".msg.bad")).not.toBeNull(),
    );
  });
});
