import { CodeXml, GitBranchPlus, ListChecks, SquarePen } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import { api, type Bot, type ChatThread } from "../../lib/api";
import { type Project, projectsApi } from "../../lib/api/projects";
import { onServerEvent } from "../../lib/eventStream";
import { plainText } from "../../lib/plainText";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { ListRow } from "../../ui/ListRow";
import { Page } from "../../ui/Page";
import { Section } from "../../ui/Section";
import { Skeleton } from "../../ui/Skeleton";
import { StatusPill } from "../../ui/StatusPill";
import { reasonOf, toast } from "../../ui/toastStore";
import { Working } from "../../ui/Working";
import { AfterDialog } from "./AfterDialog";
import { OpenProject } from "./OpenProject";
import "./code.css";

/** A Bot at work sends many events in a row: look again once after they settle. */
const SETTLE_MS = 250;
/** Conversations of one project shown before 「全部」. */
const FEW = 5;
/** Faces of a list: the picture with its margin is 32px wide. */
const FACE = 32 / 28;

function useProjects() {
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [failed, setFailed] = useState(false);
  const latest = useRef(0);
  const load = useCallback(() => {
    const mine = ++latest.current;
    projectsApi
      .projects()
      .then((p) => {
        if (mine !== latest.current) return;
        setProjects(p);
        setFailed(false);
      })
      .catch(() => mine === latest.current && setFailed(true));
  }, []);
  useEffect(() => {
    load();
    let timer: number | undefined;
    const off = onServerEvent((ev) => {
      if (!/^(chat\.user|turn\.|thread\.|gate\.|loop\.)/.test(ev.kind)) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(load, SETTLE_MS);
    });
    return () => {
      window.clearTimeout(timer);
      off();
    };
  }, [load]);
  return { projects, failed, load };
}

function State({ thread }: { thread: ChatThread }) {
  const t = useT();
  if (thread.state === "waiting")
    return <StatusPill status="wait">{t("code.waiting")}</StatusPill>;
  if (thread.state !== "idle") return <Working label={t("code.running")} />;
  if (thread.failed)
    return <StatusPill status="error">{t("code.undone")}</StatusPill>;
  if (thread.unread)
    return <StatusPill status="ok">{t("code.unread")}</StatusPill>;
  return null;
}

function ProjectSection(props: {
  project: Project;
  bots: Bot[];
  reload: () => void;
}) {
  const { project, bots, reload } = props;
  const t = useT();
  const [asking, setAsking] = useState(false);
  const [all, setAll] = useState(false);
  const { name, dir, threads, check } = project;
  const shown = all ? threads : threads.slice(0, FEW);
  const now = Date.now();
  const another = async (own: boolean) => {
    try {
      // the Bot that worked here last goes on
      const made = await api.createThread(threads[0].bot_id, dir, own);
      if (own) toast.done(t("code.copied"));
      go(`#/chat/${made.bot_id}/${made.id}`);
    } catch (e) {
      toast.problem(reasonOf(e));
    }
  };
  return (
    <Section
      look="list"
      title={name}
      hint={check ? t("code.afterShown", { dir, command: check }) : dir}
      action={
        project.there ? (
          <span className="code-new">
            <IconButton
              icon={ListChecks}
              label={t("code.after", { name })}
              onClick={() => setAsking(true)}
            />
            {project.git ? (
              <IconButton
                icon={GitBranchPlus}
                label={t("code.newCopy", { name })}
                onClick={() => void another(true)}
              />
            ) : null}
            <IconButton
              icon={SquarePen}
              label={t("code.newChat", { name })}
              onClick={() => void another(false)}
            />
          </span>
        ) : (
          <StatusPill status="error">{t("code.gone")}</StatusPill>
        )
      }
    >
      {shown.map((th) => {
        const bot = bots.find((b) => b.id === th.bot_id);
        return (
          <ListRow
            key={th.id}
            lead={
              bot ? <ChatFace bot={bot} bots={bots} scale={FACE} /> : undefined
            }
            title={plainText(th.title) || t("threads.newThread")}
            meta={[bot?.name, th.own && t("code.own")]}
            href={`#/chat/${th.bot_id}/${th.id}`}
            status={<State thread={th} />}
            time={whenText(th.updated_ms, now)}
          />
        );
      })}
      {shown.length < threads.length ? (
        <div className="code-all">
          <Button variant="ghost" onClick={() => setAll(true)}>
            {t("code.all", { n: threads.length })}
          </Button>
        </div>
      ) : null}
      {asking ? (
        <AfterDialog
          project={project}
          close={() => setAsking(false)}
          done={reload}
        />
      ) : null}
    </Section>
  );
}

/**
 * 「寫程式」: the project folders of this computer, each with the conversations that work in it.
 * A project is only the folder its conversations name; opening one starts a conversation.
 */
export function CodePage({ bots }: { bots: Bot[] }) {
  const t = useT();
  const { projects, failed, load } = useProjects();
  const [opening, setOpening] = useState(false);
  const able = bots.filter((b) => b.kind === "bot");
  const open =
    able.length > 0 ? (
      <Button onClick={() => setOpening(true)}>{t("code.openProject")}</Button>
    ) : undefined;
  const none = projects?.length === 0;
  return (
    <Page title={t("code.title")} actions={projects?.length ? open : undefined}>
      {failed ? <ErrorNote text={t("code.failed")} retry={load} /> : null}
      {!projects && !failed ? <Skeleton /> : null}
      {none ? (
        <EmptyState
          icon={CodeXml}
          text={t(able.length > 0 ? "code.none" : "code.noBots")}
          action={open}
        />
      ) : null}
      {projects?.map((p) => (
        <ProjectSection key={p.dir} project={p} bots={bots} reload={load} />
      ))}
      {opening ? (
        <OpenProject
          bots={able}
          last={projects?.[0]?.threads[0]?.bot_id}
          close={() => setOpening(false)}
        />
      ) : null}
    </Page>
  );
}
