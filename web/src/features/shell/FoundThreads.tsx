import { useT } from "../../i18n";
import type { Bot, SearchHit } from "../../lib/api";
import { plainText } from "../../lib/plainText";
import type { Found } from "./useFound";
import "./found.css";

/** Where a hit leads: its conversation, at the message when it is one. */
export const hitHref = (h: SearchHit) =>
  `#/chat/${h.bot_id}/${h.thread_id}${h.seq ? `/${h.seq}` : ""}`;

/** The conversations a search found, under the Bots it found: the same on a computer and a phone. */
export function FoundThreads(props: {
  found: Found;
  bots: Bot[];
  /** Whether Bots were found too: then no conversation is nothing to speak of. */
  others: boolean;
  /** One was opened. */
  done?: () => void;
}) {
  const t = useT();
  const { hits, error } = props.found;
  if (error) return <p className="found-none error">{error}</p>;
  if (!hits) return null;
  if (hits.length === 0)
    return props.others ? null : (
      <p className="found-none sub">{t("shell.find.none")}</p>
    );
  const name = (id: number) => props.bots.find((b) => b.id === id)?.name ?? "";
  return (
    <>
      <h2 className="found-head">{t("shell.find.threads")}</h2>
      <ul className="found" aria-label={t("shell.find.results")}>
        {hits.map((h) => (
          <li key={`${h.kind}-${h.thread_id}-${h.seq}`}>
            <a className="hit" href={hitHref(h)} onClick={props.done}>
              <span className="hit-where">
                {[
                  name(h.bot_id),
                  h.kind === "title"
                    ? t("shell.find.titleMatch")
                    : h.thread_title,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
              <span className="hit-text">
                {h.kind === "title" ? h.thread_title : plainText(h.snippet)}
              </span>
            </a>
          </li>
        ))}
      </ul>
    </>
  );
}
