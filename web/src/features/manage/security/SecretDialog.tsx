import { KeyRound, TriangleAlert, X } from "lucide-react";
import { useState } from "react";
import type { Bot } from "../../../lib/api";
import { type Secret, secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Segmented } from "../../../ui/Segmented";
import { saving } from "../../../ui/toastStore";
import { type Draft, draftProblem, toggleBot } from "./secrets";

function startDraft(s: Secret | null): Draft {
  return {
    kind: s?.kind === "service_key" ? "service_key" : "command_key",
    name: s?.name ?? "",
    env_name: s?.env_name ?? "",
    value: "",
    hint: s?.hint ?? "",
    bots: s?.bots ?? [],
  };
}

/** Add a secret, or edit one: the value is write-only, so editing starts empty. */
export function SecretDialog({
  secret,
  bots,
  onClose,
  onSaved,
}: {
  secret: Secret | null;
  bots: Bot[];
  onClose: () => void;
  onSaved: () => void;
}) {
  const editing = secret !== null;
  const [d, setD] = useState<Draft>(() => startDraft(secret));
  const [busy, setBusy] = useState(false);
  const [shown, setShown] = useState(false);
  const set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const problem = draftProblem(d, editing);
  const insecure = location.protocol !== "https:";
  const forCommand = d.kind === "command_key";

  async function save() {
    setBusy(true);
    const body = {
      name: d.name.trim(),
      hint: d.hint.trim(),
      ...(forCommand ? { env_name: d.env_name, bots: d.bots } : {}),
      ...(d.value ? { value: d.value } : {}),
    };
    const done = await saving(() =>
      secret
        ? secretsApi.change(secret.id, body)
        : secretsApi.add({ kind: d.kind, bots: [], ...body, value: d.value }),
    );
    setBusy(false);
    if (done) onSaved();
  }

  return (
    <div className="overlay">
      <div
        className="dialog secret-dialog"
        role="dialog"
        aria-label={editing ? "修改秘密" : "新增秘密"}
      >
        <h2>
          <KeyRound size={18} />
          {editing ? "修改秘密" : "新增秘密"}
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label="關閉"
            onClick={onClose}
          >
            <X size={18} />
          </button>
        </h2>
        {!editing && (
          <Segmented
            label="種類"
            value={d.kind}
            options={[
              { value: "command_key", label: "指令密鑰" },
              { value: "service_key", label: "服務金鑰" },
            ]}
            onChange={(kind) => set({ kind })}
          />
        )}
        <label className="field">
          <span>名稱</span>
          <input
            value={d.name}
            placeholder="github"
            onChange={(e) => set({ name: e.target.value })}
          />
        </label>
        {forCommand && (
          <label className="field">
            <span>變數</span>
            <input
              className="mono"
              value={d.env_name}
              placeholder="GITHUB_TOKEN"
              onChange={(e) => set({ env_name: e.target.value })}
            />
          </label>
        )}
        <div className="field">
          <span>值</span>
          <input
            aria-label="值"
            className="mono"
            type={shown ? "text" : "password"}
            autoComplete="off"
            value={d.value}
            placeholder={editing ? "留空表示不改（存好後不會再顯示）" : ""}
            onChange={(e) => set({ value: e.target.value })}
          />
          <Button size="sm" onClick={() => setShown(!shown)}>
            {shown ? "隱藏" : "顯示"}
          </Button>
        </div>
        <label className="field">
          <span>提示</span>
          <input
            value={d.hint}
            placeholder="給 Bot 看的，例如：gh 指令用"
            onChange={(e) => set({ hint: e.target.value })}
          />
        </label>
        {forCommand && (
          <fieldset className="secret-bots">
            <legend>Bot 可以用</legend>
            {bots.length === 0 && <p className="sub">還沒有 Bot</p>}
            {bots
              .filter((b) => b.kind === "bot")
              .map((b) => (
                <label key={b.id}>
                  <input
                    type="checkbox"
                    checked={d.bots.includes(b.id)}
                    onChange={() => set({ bots: toggleBot(d.bots, b.id) })}
                  />
                  {b.name}
                </label>
              ))}
            <p className="sub">
              勾選的 Bot 才能在指令裡用 {"{{secret:名稱}}"}，看不到內容。
            </p>
          </fieldset>
        )}
        {insecure && (
          <p className="secret-warn" role="note">
            <TriangleAlert size={14} />
            目前沒有加密連線，建議改用 https
          </p>
        )}
        {problem && d.name !== "" && <p className="error">{problem}</p>}
        <div className="actions">
          <Button onClick={onClose}>取消</Button>
          <Button
            variant="primary"
            disabled={busy || problem !== ""}
            onClick={save}
          >
            {editing ? "儲存" : "新增"}
          </Button>
        </div>
      </div>
    </div>
  );
}
