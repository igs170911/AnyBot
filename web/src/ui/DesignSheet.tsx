import { Button } from "./Button";
import { StatusPill } from "./StatusPill";
import { ToastView } from "./Toast";
import "./design.css";

const SPACES = [
  ["--s1", 8],
  ["--s2", 12],
  ["--s3", 16],
  ["--s4", 24],
] as const;
const RADII = [
  ["--r1", "10 按鈕、輸入"],
  ["--r2", "14 卡片"],
  ["--r3", "20 對話框"],
] as const;

/** `#/design`: every token and shared component on one page. */
export function DesignSheet() {
  return (
    <main className="ds">
      <h1>AnyBot 設計規範（樣張）</h1>
      <p className="ds-sub">全站只用這些值；新畫面直接拿元件，不自己寫樣式</p>
      <div className="ds-grid">
        <section className="ds-card">
          <h2>間距：4 種</h2>
          <div className="ds-bars">
            {SPACES.map(([v, n]) => (
              <i
                key={v}
                style={{
                  width: `calc(var(${v}) * 2)`,
                  height: `calc(var(${v}) * 2.4)`,
                }}
              >
                {n}
              </i>
            ))}
          </div>
          <h2>圓角：3 種</h2>
          <div className="ds-radii">
            {RADII.map(([v, label]) => (
              <figure key={v}>
                <div style={{ borderRadius: `var(${v})` }} />
                <figcaption>{label}</figcaption>
              </figure>
            ))}
          </div>
        </section>
        <section className="ds-card">
          <h2>按鈕：3 種＋危險</h2>
          <div className="ds-row">
            <Button variant="primary">主要</Button>
            <Button>次要</Button>
            <Button variant="ghost">文字</Button>
            <Button variant="danger">刪除</Button>
            <Button variant="primary" size="sm">
              小的
            </Button>
          </div>
          <h2>字級</h2>
          <p className="ds-t1">頁標題 22</p>
          <p className="ds-t2">區塊標題 15</p>
          <p className="ds-t3">內文 14</p>
          <p className="ds-t4">Bot 回答 15.5（襯線）</p>
          <p className="ds-t5">說明 12</p>
        </section>
        <section className="ds-card">
          <h2>狀態色</h2>
          <div className="ds-row">
            <StatusPill status="ok">可以用</StatusPill>
            <StatusPill status="wait">等你</StatusPill>
            <StatusPill status="error">出錯了</StatusPill>
            <StatusPill status="untested">還沒測試</StatusPill>
            <StatusPill status="running">進行中</StatusPill>
          </div>
          <h2>回饋</h2>
          <div className="ds-toasts">
            <ToastView toast={{ id: 1, kind: "saved", text: "已儲存" }} />
            <ToastView
              toast={{
                id: 2,
                kind: "error",
                text: "沒存上：連不到主機",
                retry: () => {},
              }}
            />
          </div>
        </section>
      </div>
    </main>
  );
}
