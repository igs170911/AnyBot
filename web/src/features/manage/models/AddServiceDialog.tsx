import { CircleAlert, CircleCheck, Plus, RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import {
  ApiError,
  api,
  type ProviderTemplate,
  type TestResult,
} from "../../../lib/api";
import { Segmented } from "../../../ui/Segmented";
import { AgentCards } from "./AgentCards";

export function AddServiceDialog({
  onClose,
  onAdded,
}: {
  onClose: () => void;
  onAdded: () => void;
}) {
  const [templates, setTemplates] = useState<ProviderTemplate[]>([]);
  const [chosen, setChosen] = useState("自訂");
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [protocol, setProtocol] = useState("openai");
  const [key, setKey] = useState("");
  const [result, setResult] = useState<TestResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [way, setWay] = useState<"api" | "agent">("api");

  useEffect(() => {
    api
      .providerTemplates()
      .then(setTemplates)
      .catch(() => setError("讀不到範本"));
  }, []);

  function pick(label: string) {
    setChosen(label);
    setResult(null);
    const t = templates.find((x) => x.name === label);
    if (!t) return;
    setName(label === "自訂" ? "" : t.name);
    setUrl(t.base_url);
    setProtocol(t.protocol);
  }

  async function test() {
    setBusy(true);
    setResult(null);
    try {
      setResult(await api.testAddress(url, protocol, key));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "測試失敗");
    } finally {
      setBusy(false);
    }
  }

  async function add() {
    setBusy(true);
    setError("");
    try {
      const p = await api.addProvider({ name, protocol, base_url: url, key });
      await api.testProvider(p.id);
      onAdded();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "加不進去");
      setBusy(false);
    }
  }

  return (
    <div className="overlay">
      <div
        className={way === "agent" ? "dialog wide" : "dialog"}
        role="dialog"
        aria-label="加服務"
      >
        <h2>
          <Plus size={18} />
          加服務
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label="關閉"
            onClick={onAdded}
          >
            <X size={18} />
          </button>
        </h2>
        <Segmented
          label="加入方式"
          value={way}
          options={[
            { value: "api", label: "API" },
            { value: "agent", label: "外接 Agent" },
          ]}
          onChange={setWay}
        />
        {way === "agent" ? (
          <AgentCards onClose={onClose} onFinish={onAdded} />
        ) : (
          <>
            <Segmented
              label="範本"
              value={chosen}
              options={templates.map((t) => ({ value: t.name, label: t.name }))}
              onChange={pick}
            />
            <label className="field">
              <span>名稱</span>
              <input value={name} onChange={(e) => setName(e.target.value)} />
            </label>
            <label className="field">
              <span>網址</span>
              <input
                className="mono"
                value={url}
                placeholder="http://主機:11434/v1"
                onChange={(e) => {
                  setUrl(e.target.value);
                  setResult(null);
                }}
              />
            </label>
            <label className="field">
              <span>金鑰</span>
              <input
                type="password"
                autoComplete="off"
                value={key}
                placeholder="不需要金鑰就留空"
                onChange={(e) => {
                  setKey(e.target.value);
                  setResult(null);
                }}
              />
            </label>
            <div className="test-row">
              <button
                type="button"
                className="btn"
                disabled={busy || !url}
                onClick={test}
              >
                <RefreshCw size={15} />
                測試連線
              </button>
              {result?.ok === true && (
                <span className="msg ok">
                  <CircleCheck size={16} />
                  連上了，找到 {result.models.length} 個模型
                </span>
              )}
              {result?.ok === false && (
                <span className="msg bad">
                  <CircleAlert size={16} />
                  {result.error.message}
                </span>
              )}
            </div>
            {error && <p className="msg bad">{error}</p>}
            <div className="actions">
              <button type="button" className="btn" onClick={onClose}>
                取消
              </button>
              <button
                type="button"
                className="btn primary"
                disabled={busy || !name.trim() || !url.trim()}
                onClick={add}
              >
                加入
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
