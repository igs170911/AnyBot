import { Inbox } from "lucide-react";
import { useT } from "../../i18n";
import { useNow, waitingCount } from "../../lib/nowStore";

const HREF = "#/now";

/** 「現在」 on top of the rail, with how many things wait for a decision. */
export function NowEntry(props: {
  on: boolean;
  /** Only faces: the words are the tooltip. */
  compact: boolean;
  close: () => void;
}) {
  const t = useT();
  const waits = waitingCount(useNow().now);
  const label =
    waits > 0
      ? `${t("now.title")} ${t("now.badge", { n: waits })}`
      : t("now.title");
  return (
    <ul className="entries now-entry">
      <li>
        <a
          href={HREF}
          className={props.on ? "on" : ""}
          aria-current={props.on ? "page" : undefined}
          onClick={props.close}
          title={props.compact ? label : undefined}
          aria-label={label}
        >
          <Inbox size={18} />
          <span className="rail-label">{t("now.title")}</span>
          {waits > 0 ? (
            <span className="now-count" aria-hidden="true">
              {waits > 99 ? "99+" : waits}
            </span>
          ) : null}
        </a>
      </li>
    </ul>
  );
}
