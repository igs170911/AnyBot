import { type FormEvent, useState } from "react";
import { BRAND_BOT_COLOR } from "../../avatar/brand";
import { PixelBot } from "../../avatar/PixelBot";
import { useT } from "../../i18n";
import { ApiError, api } from "../../lib/api";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/TextField";

const MIN = 8;

/** First run: choose the password. Afterwards: log in. */
export function AuthScreen({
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
          <PixelBot
            shape="blob"
            color={BRAND_BOT_COLOR}
            state="idle"
            scale={5}
          />
          <h1>{setup ? t("auth.setPassword") : t("auth.login")}</h1>
        </>
      )}
      <div className="auth-field">
        <span>{t("auth.password")}</span>
        <TextField
          aria-label={t("auth.password")}
          type="password"
          autoComplete={setup ? "new-password" : "current-password"}
          placeholder={setup ? t("auth.atLeast", { n: MIN }) : undefined}
          value={pw}
          onChange={(e) => setPw(e.target.value)}
        />
      </div>
      {setup && (
        <div className="auth-field">
          <span>{t("auth.again")}</span>
          <TextField
            aria-label={t("auth.again")}
            type="password"
            autoComplete="new-password"
            value={again}
            onChange={(e) => setAgain(e.target.value)}
          />
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <Button type="submit" disabled={busy || pw === ""} variant="primary">
        {setup ? t("auth.set") : t("auth.login")}
      </Button>
      {!setup && !embedded && (
        <p className="auth-forgot">
          {t("auth.forgot", { command: "anybot reset-password" })}
        </p>
      )}
    </form>
  );
  return embedded ? form : <main className="auth">{form}</main>;
}
