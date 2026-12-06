import { Bell, Send, Volume2, X } from "lucide-react";
import { type Key, useT } from "../../i18n";
import { playChime, primeChime } from "../../lib/chime";
import { deviceLabel, type NotifyState } from "../../lib/notifyCore";
import type { PushKinds } from "../../lib/pushApi";
import { go } from "../../lib/router";
import { setTabAlert, useTabAlert } from "../../lib/tabAlert";
import type { Notify } from "./useNotify";
import "./notify.css";
import { IconButton } from "../../ui/IconButton";
import { RowButton } from "../../ui/RowButton";
import { Toggle } from "../../ui/Toggle";

/** Why the switch cannot be flipped, when it cannot. */
function Notice({ state, close }: { state: NotifyState; close: () => void }) {
  const t = useT();
  if (state === "app") return <p className="nf-note">{t("notify.app")}</p>;
  if (state === "http")
    return (
      <p className="nf-note">
        {t("notify.http")}
        <RowButton
          className="nf-link"
          onClick={() => {
            close();
            go("#/manage/system/https");
          }}
        >
          {t("notify.httpLink")}
        </RowButton>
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
  const usable = state === "on" || state === "app";
  // in the desktop shell there is nothing to switch: it shows every kind
  const fixed = state === "app";
  const canSwitch = state === "on" || state === "off" || state === "blocked";
  return (
    <div className="overlay">
      <div className="dialog nf" role="dialog" aria-label={t("notify.title")}>
        <h2>
          <Bell size={16} aria-hidden="true" />
          {t("notify.title")}
          <IconButton
            className="dialog-x"
            onClick={close}
            icon={X}
            label={t("notify.close")}
          />
        </h2>
        <p className="nf-sub">
          {t("notify.device", {
            device: deviceLabel(navigator.userAgent, notify.env.standalone),
          })}
        </p>
        <div className="nf-row">
          <div>
            <strong>{t("notify.push")}</strong>
            {fixed ? null : <small>{t("notify.pushHint")}</small>}
          </div>
          <Toggle
            label={t("notify.push")}
            on={usable}
            disabled={fixed}
            onChange={(v) => {
              if (canSwitch && !notify.busy) void notify.toggle(v);
            }}
          />
        </div>
        <Notice state={state} close={close} />
        <h3>{t("notify.whatFor")}</h3>
        <div className="nf-list">
          {KINDS.map((k) => (
            <div
              key={k.key}
              className={`nf-kind${usable && !k.later ? "" : " off"}`}
            >
              <span>
                {t(k.label)}
                {k.hint ? <small>{t(k.hint)}</small> : null}
              </span>
              <Toggle
                label={t(k.label)}
                on={fixed || notify.kinds[k.key]}
                disabled={fixed || !usable || k.later || notify.busy}
                onChange={(on) => void notify.setKind(k.key, on)}
              />
            </div>
          ))}
        </div>
        <h3>{t("notify.tab")}</h3>
        <div className="nf-row">
          <strong>{t("notify.tabAlert")}</strong>
          <div className="nf-row-end">
            <RowButton
              className="nf-test nf-preview"
              aria-label={t("notify.previewAria")}
              onClick={() => {
                primeChime();
                playChime();
              }}
            >
              <Volume2 size={14} aria-hidden="true" />
              {t("notify.preview")}
            </RowButton>
            <Toggle
              label={t("notify.tabAlert")}
              on={tab}
              onChange={setTabAlert}
            />
          </div>
        </div>
        <RowButton
          className="nf-test"
          disabled={!usable || notify.busy}
          onClick={() => void notify.sendTest()}
        >
          <Send size={14} aria-hidden="true" />
          {t("notify.test")}
        </RowButton>
        {notify.message ? (
          <p className="nf-msg" role="status">
            {notify.message}
          </p>
        ) : null}
        {/* the push services are not involved in the desktop app */}
        {fixed ? null : <p className="nf-foot">{t("notify.foot")}</p>}
      </div>
    </div>
  );
}
