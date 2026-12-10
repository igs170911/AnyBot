import { Globe } from "lucide-react";
import { useT } from "../../i18n";
import { EmptyState } from "../../ui/EmptyState";
import { Page } from "../../ui/Page";
import { BrowserPane } from "./BrowserPane";
import { ScreenPane } from "./ScreenPane";
import "./live.css";

/**
 * `#/live/<conversation>/<picture>`: one picture of the Bot (its browser tab, or a machine's screen) in a
 * window of its own, for a second screen. It is the same picture and the same hands as the drawer.
 */
export function LiveWindow({
  thread,
  source,
}: {
  thread: number;
  source: string;
}) {
  const t = useT();
  const machine = source.startsWith("screen:")
    ? Number(source.slice("screen:".length))
    : 0;
  if (source === "browser") return <BrowserPane threadId={thread} standalone />;
  if (Number.isInteger(machine) && machine > 0)
    return <ScreenPane machine={machine} thread={thread} name="" standalone />;
  return (
    <Page kind="full" title={t("threads.live.panel")}>
      <EmptyState icon={Globe} text={t("threads.live.standaloneNone")} />
    </Page>
  );
}
