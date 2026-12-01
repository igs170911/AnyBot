import { useState } from "react";
import { ApiError, api, type Group } from "../../lib/api";

/** Asks for a name and makes a new section with it. */
export function GroupNameDialog({
  close,
  made,
}: {
  close: () => void;
  made: (g: Group) => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    setError("");
    try {
      made(await api.createGroup(name));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "建不起來");
      setBusy(false);
    }
  };
  return (
    <div className="overlay">
      <form
        className="dialog"
        role="dialog"
        aria-label="新增分區"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <h2>新增分區</h2>
        <input
          className="dialog-input"
          aria-label="分區名稱"
          placeholder="分區名稱"
          value={name}
          maxLength={20}
          ref={(el) => el?.focus()}
          onChange={(e) => setName(e.target.value)}
        />
        {error ? <p className="error">{error}</p> : null}
        <div className="actions">
          <button type="button" className="btn" onClick={close}>
            取消
          </button>
          <button
            type="submit"
            className="btn primary"
            disabled={busy || name.trim() === ""}
          >
            建立
          </button>
        </div>
      </form>
    </div>
  );
}
