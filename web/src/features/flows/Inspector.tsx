import { Copy, ExternalLink, FlaskConical, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot, Provider } from "../../lib/api";
import { flowRunsApi } from "../../lib/api/flowRuns";
import type { FlowNode, NodeKind } from "../../lib/api/flows";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { reasonOf, toast } from "../../ui/toastStore";
import { CardFields } from "./CardFields";
import { iconOf } from "./cardText";
import { HookField } from "./HookField";
import { WatchFields } from "./WatchFields";

/** Only these can be tried alone (FR-wf-10). */
export const TRIABLE = new Set(["bot", "model", "check"]);

/** The Bot whose conversation a tried card ran in, for 「打開對話」. */
export function triedBot(n: FlowNode): number | null {
  if (n.type === "bot") return n.bot;
  if (n.type === "check" && n.judge.by === "bot") return n.judge.bot;
  return null;
}

type Tried = { output: string; thread: number | null };

/**
 * The right panel for the selected card: its settings, 「試跑這一步」 for a
 * Bot, model or condition card (FR-wf-10), and 複製／刪除 (the trigger stays).
 */
export function Inspector({
  flowId,
  node,
  bots,
  providers,
  patch,
  duplicate,
  remove,
  close,
}: {
  flowId: number;
  node: FlowNode;
  bots: Bot[];
  providers: Provider[];
  patch: (p: Partial<NodeKind>) => void;
  duplicate: () => void;
  remove: () => void;
  close: () => void;
}) {
  const t = useT();
  const [tried, setTried] = useState<Tried | null>(null);
  const [trying, setTrying] = useState(false);
  // a different card: the last try was of the other one
  const [triedOf, setTriedOf] = useState(node.id);
  if (triedOf !== node.id) {
    setTriedOf(node.id);
    setTried(null);
  }
  const Icon = iconOf(node);
  const tryIt = () => {
    setTrying(true);
    flowRunsApi
      .tryCard(flowId, node.id)
      .then((r) => setTried({ output: r.output, thread: r.thread_id }))
      .catch((e: unknown) => toast.failed(reasonOf(e)))
      .finally(() => setTrying(false));
  };
  const bot = triedBot(node);
  return (
    <aside className="fl-side fl-float" aria-label={t("flows.settings")}>
      <div className="fl-side-head">
        <Icon size={16} aria-hidden="true" />
        <h2>{t(`flows.kind.${node.type}`)}</h2>
        {node.type === "trigger" ? null : (
          <>
            <IconButton
              icon={Copy}
              label={t("flows.duplicate")}
              onClick={duplicate}
            />
            <IconButton
              icon={Trash2}
              label={t("flows.remove")}
              onClick={remove}
            />
          </>
        )}
        <IconButton icon={X} label={t("flows.closeSettings")} onClick={close} />
      </div>
      <div className="fl-side-body">
        <CardFields
          node={node}
          bots={bots}
          providers={providers}
          patch={patch}
        />
        {node.type === "trigger" && node.on === "webhook" ? (
          <HookField flowId={flowId} />
        ) : null}
        {node.type === "trigger" && node.on === "watch" ? (
          <WatchFields
            flowId={flowId}
            watch={node.watch ?? { url: "", words: "" }}
            rule={node.rule}
            patch={patch}
          />
        ) : null}
        {TRIABLE.has(node.type) ? (
          <Button onClick={tryIt} disabled={trying} aria-busy={trying}>
            <FlaskConical size={16} aria-hidden="true" />
            {t("flows.try")}
          </Button>
        ) : null}
        {tried ? (
          <div className="fl-tried">
            <span className="sub">{t("flows.tried")}</span>
            <p>{tried.output}</p>
            {tried.thread && bot ? (
              <a href={`#/chat/${bot}/${tried.thread}`}>
                <ExternalLink size={16} aria-hidden="true" />
                {t("flows.openThread")}
              </a>
            ) : null}
          </div>
        ) : null}
      </div>
    </aside>
  );
}
