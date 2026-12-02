import { Check, Copy, ShieldCheck } from "lucide-react";
import { useState } from "react";
import { ApiError } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { saving } from "../../../ui/toastStore";
import { Words } from "./Words";

/** 還原金鑰: 24 words shown once at first setup, again after the password; and the way back in. */
export function RecoveryCard({
  acknowledged,
  locked,
  onChanged,
}: {
  acknowledged: boolean;
  locked: string | null;
  onChanged: () => void;
}) {
  const [words, setWords] = useState<string[] | null>(null);
  const [asking, setAsking] = useState(false);
  const [password, setPassword] = useState("");
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState("");
  const [restoring, setRestoring] = useState(locked !== null);
  const [typed, setTyped] = useState("");

  async function show(pw?: string) {
    setError("");
    try {
      setWords(await secretsApi.recoveryWords(pw));
      setAsking(false);
      setPassword("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "讀不到還原金鑰");
    }
  }

  async function copy() {
    setCopied(await copyText((words ?? []).join(" ")));
    setTimeout(() => setCopied(false), 1500);
  }

  async function saved() {
    await secretsApi.ackRecovery();
    setWords(null);
    onChanged();
  }

  async function restore() {
    const ok = await saving(async () => {
      await secretsApi.restoreRecovery(typed);
      return true;
    });
    if (ok) {
      setTyped("");
      setRestoring(false);
      onChanged();
    }
  }

  return (
    <section className="card recovery">
      <div className="secrets-head">
        <h3>
          <ShieldCheck size={16} /> 還原金鑰
        </h3>
      </div>
      {locked && (
        <p className="error" role="alert">
          秘密打不開：{locked}。用還原金鑰解鎖。
        </p>
      )}
      <p className="sub">
        主金鑰放在這台電腦的鑰匙圈。搬到別台電腦、或鑰匙圈壞掉時，用這 24
        個英文字解開秘密。請抄下來或存進密碼管理器。
      </p>
      {!acknowledged && !words && (
        <Button variant="primary" onClick={() => show()}>
          顯示還原金鑰
        </Button>
      )}
      {acknowledged && !words && !asking && (
        <Button onClick={() => setAsking(true)}>輸入密碼再看一次</Button>
      )}
      {asking && (
        <form
          className="recovery-ask"
          onSubmit={(e) => {
            e.preventDefault();
            show(password);
          }}
        >
          <input
            type="password"
            aria-label="登入密碼"
            placeholder="登入密碼"
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
          <Button variant="primary" type="submit" disabled={!password}>
            顯示
          </Button>
          <Button onClick={() => setAsking(false)}>取消</Button>
        </form>
      )}
      {words && (
        <>
          <Words words={words} />
          <div className="actions">
            <Button onClick={copy}>
              {copied ? <Check size={14} /> : <Copy size={14} />}
              {copied ? "已複製" : "複製"}
            </Button>
            {acknowledged ? (
              <Button onClick={() => setWords(null)}>收起來</Button>
            ) : (
              <Button variant="primary" onClick={saved}>
                我已經存好了
              </Button>
            )}
          </div>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <details
        className="recovery-restore"
        open={restoring}
        onToggle={(e) => setRestoring(e.currentTarget.open)}
      >
        <summary>換電腦或鑰匙圈壞了？用還原金鑰解鎖</summary>
        <textarea
          aria-label="24 個還原字"
          rows={3}
          placeholder="把 24 個字貼在這裡，用空白隔開"
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
        />
        <div className="actions">
          <Button variant="primary" disabled={!typed.trim()} onClick={restore}>
            解鎖
          </Button>
        </div>
      </details>
    </section>
  );
}
