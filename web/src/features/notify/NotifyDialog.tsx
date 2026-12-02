import { Bell, Send, X } from "lucide-react";
import { deviceLabel, type NotifyState } from "../../lib/notifyCore";
import type { PushKinds } from "../../lib/pushApi";
import { go } from "../../lib/router";
import { setTabAlert, useTabAlert } from "../../lib/tabAlert";
import { Toggle } from "../../ui/Toggle";
import type { Notify } from "./useNotify";
import "./notify.css";

/** Why the switch cannot be flipped, when it cannot. */
function Notice({ state, close }: { state: NotifyState; close: () => void }) {
  if (state === "http")
    return (
      <p className="nf-note">
        要系統通知，請打開 https。
        <button
          type="button"
          className="nf-link"
          onClick={() => {
            close();
            go("#/manage/system");
          }}
        >
          到「管理 › 系統」打開
        </button>
      </p>
    );
  if (state === "ios-install")
    return <p className="nf-note">iPhone 要先加入主畫面（iOS 16.4 以上）。</p>;
  if (state === "unsupported")
    return <p className="nf-note">這個瀏覽器不支援系統通知。</p>;
  if (state === "blocked")
    return (
      <p className="nf-note">
        瀏覽器擋住了通知。點網址列左邊的圖示，找到「通知」改成「允許」，再回來打開。
      </p>
    );
  return null;
}

const KINDS: {
  key: keyof PushKinds;
  label: string;
  hint?: string;
  later?: boolean;
}[] = [
  {
    key: "done",
    label: "Bot 做完一件事",
    hint: "你沒在看那段對話時才跳",
  },
  { key: "ask", label: "Bot 問你問題" },
  {
    key: "approve",
    label: "等你核准",
    hint: "Bot 要做的事需要你允許，權限閘做好後開始",
    later: true,
  },
];

export function NotifyDialog({
  notify,
  close,
}: {
  notify: Notify;
  close: () => void;
}) {
  const tab = useTabAlert();
  const { state } = notify;
  const usable = state === "on";
  const canSwitch = state === "on" || state === "off" || state === "blocked";
  return (
    <div className="overlay">
      <div className="dialog nf" role="dialog" aria-label="通知">
        <h2>
          <Bell size={16} aria-hidden="true" />
          通知
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label="關閉"
            onClick={close}
          >
            <X size={16} />
          </button>
        </h2>
        <p className="nf-sub">
          這台裝置：{deviceLabel(navigator.userAgent, notify.env.standalone)}
        </p>
        <div className="nf-row">
          <div>
            <strong>在這台裝置跳系統通知</strong>
            <small>AnyBot 關掉也收得到</small>
          </div>
          <Toggle
            label="在這台裝置跳系統通知"
            on={usable}
            onChange={(v) => {
              if (canSwitch && !notify.busy) void notify.toggle(v);
            }}
          />
        </div>
        <Notice state={state} close={close} />
        <h3>要通知我的事</h3>
        <div className="nf-list">
          {KINDS.map((k) => (
            <label
              key={k.key}
              className={`nf-kind${usable && !k.later ? "" : " off"}`}
            >
              <input
                type="checkbox"
                checked={notify.kinds[k.key]}
                disabled={!usable || k.later || notify.busy}
                onChange={(e) => void notify.setKind(k.key, e.target.checked)}
              />
              <span>
                {k.label}
                {k.hint ? <small>{k.hint}</small> : null}
              </span>
            </label>
          ))}
        </div>
        <h3>這個分頁</h3>
        <div className="nf-row">
          <strong>標題顯示未讀數字、響一聲</strong>
          <Toggle
            label="標題顯示未讀數字、響一聲"
            on={tab}
            onChange={setTabAlert}
          />
        </div>
        <button
          type="button"
          className="nf-test"
          disabled={!usable || notify.busy}
          onClick={() => void notify.sendTest()}
        >
          <Send size={14} aria-hidden="true" />
          送一則測試通知
        </button>
        {notify.message ? (
          <p className="nf-msg" role="status">
            {notify.message}
          </p>
        ) : null}
        <p className="nf-foot">
          關掉時的通知經 Apple／Google 的推播服務送出，內容加密，它們看不到。
        </p>
      </div>
    </div>
  );
}
