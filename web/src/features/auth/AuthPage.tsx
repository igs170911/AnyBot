import { type FormEvent, useState } from "react";
import { PixelBot } from "../../avatar/PixelBot";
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
  const [pw, setPw] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const setup = mode === "setup";

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (setup && pw.length < MIN) return setError(`密碼至少要 ${MIN} 個字`);
    if (setup && pw !== again) return setError("兩次輸入的不一樣");
    setBusy(true);
    setError("");
    try {
      await (setup ? api.setup(pw) : api.login(pw));
      go("#/");
      done();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : "發生錯誤");
    } finally {
      setBusy(false);
    }
  }

  const form = (
    <form className="auth-card" onSubmit={submit}>
      {!embedded && (
        <>
          <PixelBot shape="blob" color="#c06244" state="idle" scale={5} />
          <h1>{setup ? "設定密碼" : "登入"}</h1>
        </>
      )}
      <label>
        密碼
        <input
          type="password"
          autoComplete={setup ? "new-password" : "current-password"}
          value={pw}
          onChange={(e) => setPw(e.target.value)}
        />
      </label>
      {setup && (
        <label>
          再輸入一次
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
        {setup ? "設定" : "登入"}
      </button>
    </form>
  );
  return embedded ? form : <main className="auth">{form}</main>;
}
