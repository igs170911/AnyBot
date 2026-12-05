import { Workflow } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type Flow, flowsApi } from "../../lib/api/flows";
import { go, replace } from "../../lib/router";
import { AutomationTabs } from "../../ui/AutomationTabs";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { reasonOf, toast } from "../../ui/toastStore";
import { PHONE, useMedia } from "../../ui/useMedia";
import { Canvas } from "./Canvas";
import { ChatBeside, type ChatSlot, openChatBeside } from "./ChatBeside";
import { FlowActions } from "./FlowActions";
import { DeleteDialog, RenameDialog } from "./FlowDialogs";
import { FlowMenu, type MenuAction } from "./FlowMenu";
import { RunBar } from "./RunBar";
import { RunLog } from "./RunLog";
import { useFlowDoc } from "./useFlowDoc";
import { useFlowList } from "./useFlowList";
import { useLit } from "./useLit";
import { useRunning } from "./useRunning";
import { Versions } from "./Versions";
import "./flows.css";

export const flowHref = (id?: number) =>
  id ? `#/automation/${id}` : "#/automation";

/** Phones get no canvas (FR-wf-2): the workflows, and where to edit them. */
function PhoneFlows({ flows }: { flows: Flow[] }) {
  const t = useT();
  return (
    <Page title={t("schedule.title")} tabs={<AutomationTabs value="flows" />}>
      <p className="sub">{t("flows.phoneNote")}</p>
      {flows.length === 0 ? (
        <EmptyState icon={Workflow} text={t("flows.empty")} />
      ) : (
        <div className="fl-phone-list">
          {flows.map((f) => (
            <ListRow
              key={f.id}
              icon={Workflow}
              title={f.name}
              meta={[
                t("flows.steps", { n: Math.max(0, f.graph.nodes.length - 1) }),
              ]}
            />
          ))}
        </div>
      )}
    </Page>
  );
}

type Asking = "rename" | "delete" | "versions" | "runs" | null;

/** 自動化 › 工作流: the canvas of one workflow, the name menu over it (wiki 18). */
export function FlowsPage({
  bots,
  flowId,
  beside,
  chat,
}: {
  bots: Bot[];
  flowId?: number;
  /** The conversation open at the right of the canvas (FR-wf-22). */
  beside?: { bot: number; thread: number };
  chat?: ChatSlot;
}) {
  const t = useT();
  const phone = useMedia(PHONE);
  const { flows } = useFlowList();
  const doc = useFlowDoc(flowId ?? null);
  const [asking, setAsking] = useState<Asking>(null);
  const running = useRunning(flowId ?? null, doc.graph, bots, doc.flush);
  const lit = useLit(flowId ?? null);
  const sideBot = bots.find((b) => b.id === beside?.bot);

  // no workflow in the address: open the latest one
  useEffect(() => {
    if (phone || flowId !== undefined || !flows?.length) return;
    replace(flowHref(flows[0].id));
  }, [phone, flowId, flows]);

  const make = (name: string, graph?: Flow["graph"]) =>
    flowsApi
      .createFlow(name, graph)
      .then((f) => go(flowHref(f.id)))
      .catch((e: unknown) => toast.failed(reasonOf(e)));

  const remove = (f: Flow) => {
    setAsking(null);
    flowsApi
      .deleteFlow(f.id)
      .then(() => {
        go(flowHref());
        toast.undoable(t("flows.deleted", { name: f.name }), () => {
          flowsApi
            .restoreFlow(f.id)
            .then(() => go(flowHref(f.id)))
            .catch(() => toast.failed(t("flows.restoreFailed")));
        });
      })
      .catch(() => toast.failed(t("flows.deleteFailed")));
  };

  const act = (a: MenuAction) => {
    const f = doc.flow;
    if (a === "new") return void make(t("flows.untitled"));
    if (!f) return;
    if (a === "copy")
      return void make(
        t("flows.copyName", { name: f.name }).slice(0, 60),
        doc.graph ?? f.graph,
      );
    setAsking(a);
  };

  if (flows === null) return <Page kind="full">{null}</Page>;
  if (phone) return <PhoneFlows flows={flows} />;
  // no workflow yet: the page reads like 日程, the empty state in the middle (docs/UI.md 七)
  if (flows.length === 0)
    return (
      <Page
        kind="full"
        title={t("flows.title")}
        tabs={<AutomationTabs value="flows" />}
      >
        <div className="fl-empty">
          <EmptyState
            icon={Workflow}
            text={t("flows.empty")}
            action={
              <Button onClick={() => void make(t("flows.untitled"))}>
                {t("flows.new")}
              </Button>
            }
          />
        </div>
      </Page>
    );
  const menu = (
    <FlowMenu
      flow={doc.flow}
      flows={flows}
      open={(id) => go(flowHref(id))}
      act={act}
    />
  );
  return (
    <Page kind="full">
      <div className="fl-split">
        <div className="fl-canvas">
          <div className="fl-top">
            {menu}
            <span className="fl-top-fill" />
            <AutomationTabs value="flows" />
            {doc.flow ? (
              <FlowActions
                going={running.view.going}
                log={() => setAsking("runs")}
                chatting={beside !== undefined}
                chat={() =>
                  beside
                    ? go(flowHref(flowId))
                    : flowId && void openChatBeside(flowId, bots)
                }
                run={running.run}
                stop={running.stop}
              />
            ) : null}
          </div>
          {doc.flow ? (
            <div className="fl-runbar-slot">
              <RunBar
                view={running.view}
                goOn={running.goOn}
                resume={running.resume}
                stop={running.stop}
              />
            </div>
          ) : null}
          {doc.flow && doc.graph && flowId !== undefined ? (
            <Canvas
              flowId={flowId}
              graph={doc.graph}
              edit={doc.edit}
              bots={bots}
              states={running.view.states}
              lit={lit}
            />
          ) : null}
        </div>
        {sideBot && beside && chat && flowId !== undefined ? (
          <ChatBeside
            flow={flowId}
            bot={sideBot}
            thread={beside.thread}
            chat={chat}
            close={() => go(flowHref(flowId))}
          />
        ) : null}
      </div>
      {asking === "rename" && doc.flow ? (
        <RenameDialog
          name={doc.flow.name}
          close={() => setAsking(null)}
          save={(name) => {
            setAsking(null);
            doc.rename(name);
          }}
        />
      ) : null}
      {asking === "versions" && flowId !== undefined ? (
        <Versions
          flowId={flowId}
          close={() => setAsking(null)}
          restored={doc.show}
        />
      ) : null}
      {asking === "runs" && flowId !== undefined && doc.graph ? (
        <RunLog
          flowId={flowId}
          graph={doc.graph}
          bots={bots}
          close={() => setAsking(null)}
        />
      ) : null}
      {asking === "delete" && doc.flow ? (
        <DeleteDialog
          name={doc.flow.name}
          close={() => setAsking(null)}
          confirm={() => doc.flow && remove(doc.flow)}
        />
      ) : null}
    </Page>
  );
}
