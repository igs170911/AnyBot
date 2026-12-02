import { Bell, Send, Volume2, X } from "lucide-react";
import { type Key, useT } from "../../i18n";
import { playChime, primeChime } from "../../lib/chime";
import { deviceLabel, type NotifyState } from "../../lib/notifyCore";
import type { PushKinds } from "../../lib/pushApi";
import { go } from "../../lib/router";
import { setTabAlert, useTabAlert } from "../../lib/tabAlert";
import { Toggle } from "../../ui/Toggle";
import type { Notify } from "./useNotify";
import "./notify.css";

/** Why the switch cannot be flipped, when it cannot. */
function Notice({ state, close }: { state: NotifyState; close: () => void }) {
  const t = useT();
  if (state === "http")
    return (
      <p className="nf-note">
        {t("notify.http")}
        <button
          type="button"
          className="nf-link"
          onClick={() => {
            close();
            go("#/manage/system");
          }}
        >
          {t("notify.httpLink")}
        </button>
      </p>
    );
  if (state === "ios-install")
    return <p className="nf-note">{t("notify.iosInstall")}</p>;
  if (state === "unsupported")
    return <p className="nf-note">{t("notify.unsupported")}</p>;
  if (state === "blocked")
    return <p className="nf-note">{t("notify.blocked")}</p>;
  return null;
}

const KINDS: {
  key: keyof PushKinds;
  label: Key;
  hint?: Key;
  later?: boolean;
}[] = [
  {
    key: "done",
    label: "notify.kind.done",
    hint: "notify.kind.doneHint",
  },
  { key: "ask", label: "notify.kind.ask" },
  {
    key: "approve",
    label: "notify.kind.approve",
    hint: "notify.kind.approveHint",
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
  const t = useT();
  const tab = useTabAlert();
  const { state } = notify;
  const usable = state === "on";
  const canSwitch = state === "on" || state === "off" || state === "blocked";
  return (
    <div className="overlay">
      <div className="dialog nf" role="dialog" aria-label={t("notify.title")}>
        <h2>
          <Bell size={16} aria-hidden="true" />
          {t("notify.title")}
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label={t("notify.close")}
            onClick={close}
          >
            <X size={16} />
          </button>
        </h2>
        <p className="nf-sub">
          {t("notify.device", {
            device: deviceLabel(navigator.userAgent, notify.env.standalone),
          })}
        </p>
        <div className="nf-row">
          <div>
            <strong>{t("notify.push")}</strong>
            <small>{t("notify.pushHint")}</small>
          </div>
          <Toggle
            label={t("notify.push")}
            on={usable}
            onChange={(v) => {
              if (canSwitch && !notify.busy) void notify.toggle(v);
            }}
          />
        </div>
        <Notice state={state} close={close} />
        <h3>{t("notify.whatFor")}</h3>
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
                {t(k.label)}
                {k.hint ? <small>{t(k.hint)}</small> : null}
              </span>
            </label>
          ))}
        </div>
        <h3>{t("notify.tab")}</h3>
        <div className="nf-row">
          <strong>{t("notify.tabAlert")}</strong>
          <div className="nf-row-end">
            <button
              type="button"
              className="nf-test nf-preview"
              aria-label={t("notify.previewAria")}
              onClick={() => {
                primeChime();
                playChime();
              }}
            >
              <Volume2 size={14} aria-hidden="true" />
              {t("notify.preview")}
            </button>
            <Toggle
              label={t("notify.tabAlert")}
              on={tab}
              onChange={setTabAlert}
            />
          </div>
        </div>
        <button
          type="button"
          className="nf-test"
          disabled={!usable || notify.busy}
          onClick={() => void notify.sendTest()}
        >
          <Send size={14} aria-hidden="true" />
          {t("notify.test")}
        </button>
        {notify.message ? (
          <p className="nf-msg" role="status">
            {notify.message}
          </p>
        ) : null}
        <p className="nf-foot">{t("notify.foot")}</p>
      </div>
    </div>
  );
}
