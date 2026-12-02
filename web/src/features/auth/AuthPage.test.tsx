import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { AuthPage } from "./AuthPage";

configure({ asyncUtilTimeout: 5000 });

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.location.hash = "";
});

const pwFields = () =>
  Array.from(
    document.querySelectorAll<HTMLInputElement>('input[type="password"]'),
  );
const submit = () =>
  fireEvent.submit(document.querySelector("form") as HTMLFormElement);

describe("AuthPage", () => {
  it("login posts the password, goes home and calls done", async () => {
    const api = fakeApi({ "POST /auth/login": { device_id: "d" } });
    const done = vi.fn();
    window.location.hash = "#/manage/bot";
    render(<AuthPage mode="login" done={done} />);
    expect(
      screen.getByText(t("auth.forgot", { command: "anybot reset-password" })),
    ).toBeTruthy();
    expect(
      (
        screen.getByRole("button", {
          name: t("auth.login"),
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    fireEvent.change(pwFields()[0], { target: { value: "hunter22" } });
    submit();
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(api.called("POST /auth/login")[0].body).toEqual({
      password: "hunter22",
    });
    expect(window.location.hash).toBe("#/");
  });

  it("a wrong password shows the server's message", async () => {
    fakeApi({ "POST /auth/login": () => reply(401, { error: "nope" }) });
    const done = vi.fn();
    render(<AuthPage mode="login" done={done} />);
    fireEvent.change(pwFields()[0], { target: { value: "x" } });
    submit();
    expect((await screen.findByRole("alert")).textContent).toBeTruthy();
    expect(done).not.toHaveBeenCalled();
  });

  it("setup refuses a short password and a mismatch without calling the server", () => {
    const api = fakeApi({});
    render(<AuthPage mode="setup" done={() => {}} />);
    const [a, b] = pwFields();
    fireEvent.change(a, { target: { value: "short" } });
    submit();
    expect(screen.getByRole("alert").textContent).toBe(
      t("auth.tooShort", { n: 8 }),
    );
    fireEvent.change(a, { target: { value: "longenough1" } });
    fireEvent.change(b, { target: { value: "different11" } });
    submit();
    expect(screen.getByRole("alert").textContent).toBe(t("auth.mismatch"));
    expect(api.calls).toHaveLength(0);
  });

  it("setup with matching passwords posts to /auth/setup; embedded has no title", async () => {
    const api = fakeApi({ "POST /auth/setup": { device_id: "d" } });
    const done = vi.fn();
    render(<AuthPage mode="setup" done={done} embedded />);
    expect(screen.queryByRole("heading")).toBeNull();
    const [a, b] = pwFields();
    fireEvent.change(a, { target: { value: "longenough1" } });
    fireEvent.change(b, { target: { value: "longenough1" } });
    submit();
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(api.called("POST /auth/setup")[0].body).toEqual({
      password: "longenough1",
    });
  });
});
