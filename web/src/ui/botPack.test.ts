import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "./toastStore";
import { botPack } from "./useBotPack";

let clicked: HTMLAnchorElement[] = [];
let picked: File | null = null;

beforeEach(() => {
  clicked = [];
  location.hash = "";
  vi.stubGlobal(
    "URL",
    Object.assign(URL, {
      createObjectURL: () => "blob:x",
      revokeObjectURL: () => {},
    }),
  );
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    clicked.push(this);
  });
  vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(function (
    this: HTMLInputElement,
  ) {
    Object.defineProperty(this, "files", { value: picked ? [picked] : [] });
    if (picked) this.onchange?.(new Event("change"));
    else this.oncancel?.(new Event("cancel"));
  });
});
afterEach(() => {
  resetToasts();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("copy", () => {
  it("copies_the_bot_toasts_its_name_and_tells_the_lists", async () => {
    const api = fakeApi({ "POST /bots/:id/copy": { id: 9, name: "小研 2" } });
    const changed = vi.fn();
    await botPack(changed).copy({ id: 4 });
    expect(api.called("POST /bots/:id/copy")).toHaveLength(1);
    expect(changed).toHaveBeenCalledTimes(1);
    expect(currentToasts()[0].text).toContain("小研 2");
  });

  it("a_failed_copy_does_not_refresh_the_lists", async () => {
    fakeApi({ "POST /bots/:id/copy": () => reply(500, { error: "壞" }) });
    const changed = vi.fn();
    await botPack(changed).copy({ id: 4 });
    expect(changed).not.toHaveBeenCalled();
    expect(currentToasts()[0].kind).toBe("error");
  });
});

describe("exportFile", () => {
  it("downloads_the_pack_as_a_named_anybot_file", async () => {
    fakeApi({ "GET /bots/:id/export": { v: 1 } });
    await botPack(() => {}).exportFile({ id: 4, name: "a/b" });
    expect(clicked[0].download).toBe("a_b.anybot");
    expect(currentToasts()[0].text).toContain("a_b.anybot");
  });

  it("an_export_error_is_toasted", async () => {
    fakeApi({ "GET /bots/:id/export": () => reply(404, { error: "沒有" }) });
    await botPack(() => {}).exportFile({ id: 4, name: "x" });
    expect(clicked).toHaveLength(0);
    expect(currentToasts()[0].text).toContain("沒有");
  });
});

describe("importFile", () => {
  it("sends_the_parsed_file_and_opens_the_new_bots_settings", async () => {
    picked = new File([JSON.stringify({ name: "x" })], "x.anybot");
    const api = fakeApi({ "POST /bots/import": { id: 12, name: "新" } });
    const changed = vi.fn();
    await botPack(changed).importFile();
    expect(api.called("POST /bots/import")[0].body).toEqual({ name: "x" });
    expect(changed).toHaveBeenCalled();
    expect(location.hash).toBe("#/manage/bot/12");
    expect(currentToasts()[0].text).toContain("新");
  });

  it("cancelling_the_picker_does_nothing", async () => {
    picked = null;
    const api = fakeApi();
    await botPack(() => {}).importFile();
    expect(api.calls).toHaveLength(0);
    expect(currentToasts()).toHaveLength(0);
  });

  it("a_file_that_is_not_json_is_refused_without_a_request", async () => {
    picked = new File(["nope"], "x.anybot");
    const api = fakeApi();
    await botPack(() => {}).importFile();
    expect(api.calls).toHaveLength(0);
    expect(currentToasts()[0].text).toContain(t("ui.pack.notBotFile"));
  });

  it("a_server_refusal_is_toasted_and_nothing_opens", async () => {
    picked = new File(["{}"], "x.anybot");
    fakeApi({ "POST /bots/import": () => reply(400, { error: "格式不對" }) });
    await botPack(() => {}).importFile();
    expect(location.hash).toBe("");
    expect(currentToasts()[0].text).toContain("格式不對");
  });
});
