import { type FormEvent, useState } from "react";
import { PixelBot } from "../../avatar/PixelBot";
import { useT } from "../../i18n";
import { ApiError, api } from "../../lib/api";
import { go } from "../../lib/router";

const MIN = 8;

/** First run: choose the password. Afterwards: log in. */
export function AuthPage({
  mode,
  done,
  embedded = false,
}: {
  mode: "setup" | "login";
  done: () => void;
  /** Only the form: the first-run steps supply the Bot and the title. */
  embedded?: boolean;
}) {
  const t = useT();
  const [pw, setPw] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const setup = mode === "setup";

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (setup && pw.length < MIN)
      return setError(t("auth.tooShort", { n: MIN }));
    if (setup && pw !== again) return setError(t("auth.mismatch"));
    setBusy(true);
    setError("");
    try {
      await (setup ? api.setup(pw) : api.login(pw));
      go("#/");
      done();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : t("auth.error"));
    } finally {
      setBusy(false);
    }
  }

  const form = (
    <form className="auth-card" onSubmit={submit}>
      {!embedded && (
        <>
          <PixelBot shape="blob" color="#c06244" state="idle" scale={5} />
          <h1>{setup ? t("auth.setPassword") : t("auth.login")}</h1>
        </>
      )}
      <label>
        {t("auth.password")}
        <input
          type="password"
          autoComplete={setup ? "new-password" : "current-password"}
          value={pw}
          onChange={(e) => setPw(e.target.value)}
        />
      </label>
      {setup && (
        <label>
          {t("auth.again")}
          <input
            type="password"
            autoComplete="new-password"
            value={again}
            onChange={(e) => setAgain(e.target.value)}
          />
        </label>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <button type="submit" className="primary" disabled={busy || pw === ""}>
        {setup ? t("auth.set") : t("auth.login")}
      </button>
      {!setup && !embedded && (
        <p className="auth-forgot">
          {t("auth.forgot", { command: "anybot reset-password" })}
        </p>
      )}
    </form>
  );
  return embedded ? form : <main className="auth">{form}</main>;
}
