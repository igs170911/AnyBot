import { ArrowLeft } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type Flow, flowsApi } from "../../lib/api/flows";
import { flowChatHref } from "../../lib/flowBeside";
import { go } from "../../lib/router";
import { AutomationTabs } from "../../ui/AutomationTabs";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { Page } from "../../ui/Page";
import { reasonOf, toast } from "../../ui/toastStore";
import { PHONE, useMedia } from "../../ui/useMedia";
import { Canvas } from "./Canvas";
import { ChatBeside, type ChatSlot, openChatBeside } from "./ChatBeside";
import { FlowActions } from "./FlowActions";
import { DeleteDialog, RenameDialog } from "./FlowDialogs";
import { FlowMenu, type MenuAction } from "./FlowMenu";
import { FlowsFrame } from "./FlowsFrame";
import { FlowsOverview } from "./FlowsOverview";
import { PhoneFlows } from "./PhoneFlows";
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

type Asking = "rename" | "delete" | "versions" | "runs" | null;

/**
 * 自動化 › 工作流 (wiki 18): overview management page at `#/automation`
 * (Bot categorisation, search, pagination), and canvas editor at `#/automation/:id`.
 */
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
  const { flows, failed, reload } = useFlowList();
  const doc = useFlowDoc(flowId ?? null);
  const [asking, setAsking] = useState<Asking>(null);
  const running = useRunning(flowId ?? null, doc.graph, bots, doc.flush);
  const lit = useLit(flowId ?? null);
  const sideBot = bots.find((b) => b.id === beside?.bot);

  const make = (name: string, graph?: Flow["graph"]) =>
    flowsApi
      .createFlow(name, graph)
      .then((f) => go(flowHref(f.id)))
      .catch((e: unknown) => toast.failed(reasonOf(e)));

  const copyFlow = (f: Flow, graph?: Flow["graph"]) =>
    void make(
      t("flows.copyName", { name: f.name }).slice(0, 60),
      graph ?? f.graph,
    );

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
    if (a === "copy") return copyFlow(f, doc.graph ?? f.graph);
    setAsking(a);
  };

  if (phone) {
    if (flows === null)
      return (
        <FlowsFrame>
          {failed ? (
            <ErrorNote text={t("flows.loadFailed")} retry={reload} />
          ) : null}
        </FlowsFrame>
      );
    return <PhoneFlows flows={flows} bots={bots} />;
  }

  if (flowId === undefined) {
    return (
      <FlowsOverview
        bots={bots}
        onCreate={() => void make(t("flows.untitled"))}
        onCopy={(f) => copyFlow(f)}
      />
    );
  }

  if (flows === null && !failed) return <Page kind="full">{null}</Page>;

  const menu = (
    <FlowMenu
      flow={doc.flow}
      flows={flows ?? []}
      open={(id) => go(flowHref(id))}
      openAll={() => go(flowHref())}
      act={act}
    />
  );
  return (
    <Page kind="full">
      <div className="fl-split">
        <div className="fl-canvas">
          <div className="fl-top">
            <IconButton
              icon={ArrowLeft}
              label={t("flows.overview.backToList")}
              onClick={() => go(flowHref())}
            />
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
          {doc.failed ? (
            <ErrorNote text={t("flows.oneFailed")} retry={doc.reload} />
          ) : null}
          {doc.flow && doc.graph ? (
            <Canvas
              flowId={flowId}
              graph={doc.graph}
              edit={doc.edit}
              bots={bots}
              states={running.view.states}
              lit={lit}
              chats={running.view.chats}
              openChat={(c) => go(flowChatHref(flowId, c.bot, c.thread))}
            />
          ) : null}
        </div>
        {sideBot && beside && chat ? (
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
      {asking === "versions" ? (
        <Versions
          flowId={flowId}
          close={() => setAsking(null)}
          restored={doc.show}
        />
      ) : null}
      {asking === "runs" && doc.graph ? (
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
