import { LayoutTemplate, MonitorPlay, SquarePen } from "lucide-react";
import {
  type ComponentType,
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useState,
} from "react";
import { AuthScreen } from "./features/auth/AuthScreen";
import { BotDrawer, BotDrawerButton } from "./features/botdrawer/BotDrawer";
import { ChatTitle } from "./features/chat/ChatTitle";
import { ChatView } from "./features/chat/ChatView";
import { CONTEXT_SLOT } from "./features/chat/ContextChip";
import { makeChatKey } from "./features/chat/chatKey";
import { WaitingRow } from "./features/chat/WaitingRow";
import { ThreadFilesDrawer } from "./features/files/ThreadFilesDrawer";
import { LiveDrawer } from "./features/live/LiveDrawer";
import { LiveWindow } from "./features/live/LiveWindow";
import { FaceDialog } from "./features/manage/bots/FaceDialog";
import { PageDrawer } from "./features/pages/PageDrawer";
import { Palette } from "./features/palette/Palette";
import { SetupFlow } from "./features/setup/SetupFlow";
import { NewDialog } from "./features/shell/NewDialog";
import { OfflineScreen } from "./features/shell/OfflineScreen";
import { Shell } from "./features/shell/Shell";
import { ThreadMenu } from "./features/threads/ThreadMenu";
import { ThreadSwitcher } from "./features/threads/ThreadSwitcher";
import { Tips } from "./features/tips/Tips";
import { t } from "./i18n";
import { type AuthState, api } from "./lib/api";
import { openLive } from "./lib/liveStore";
import { newThread } from "./lib/newThread";
import { openPageDrawer } from "./lib/pageDrawerStore";
import { go, useRoute } from "./lib/router";
import { IconButton } from "./ui/IconButton";
import { useSideWidths } from "./ui/sideWidth";
import { ToastHost } from "./ui/Toast";
import { reasonOf, saving, toast } from "./ui/toastStore";

/** A page the first screen does not need, loaded the first time it opens. */
function later<P extends object>(load: () => Promise<ComponentType<P>>) {
  const Page = lazy(() => load().then((c) => ({ default: c })));
  return (props: P) => (
    <Suspense fallback={null}>
      <Page {...props} />
    </Suspense>
  );
}

const FaceGallery = later(() =>
  import("./avatar/FaceGallery").then((m) => m.FaceGallery),
);
const FilesPage = later(() =>
  import("./features/files/FilesPage").then((m) => m.FilesPage),
);
const PagesPage = later(() =>
  import("./features/pages/PagesPage").then((m) => m.PagesPage),
);
const ManageShell = later(() =>
  import("./features/manage/ManageShell").then((m) => m.ManageShell),
);
const CodePage = later(() =>
  import("./features/code/CodePage").then((m) => m.CodePage),
);
const FlowsRoute = later(() =>
  import("./features/flows/FlowsRoute").then((m) => m.FlowsRoute),
);
const SchedulePage = later(() =>
  import("./features/schedule/SchedulePage").then((m) => m.SchedulePage),
);
const MemoryRoute = later(() =>
  import("./features/memory/MemoryRoute").then((m) => m.MemoryRoute),
);
const TasksPage = later(() =>
  import("./features/tasks/TasksPage").then((m) => m.TasksPage),
);
const NowPage = later(() =>
  import("./features/now/NowPage").then((m) => m.NowPage),
);
const DesignSheet = later(() =>
  import("./ui/DesignSheet").then((m) => m.DesignSheet),
);

/** One per page: see makeChatKey. */
const chatKey = makeChatKey();

function AppBody() {
  const route = useRoute();
  const [auth, setAuth] = useState<AuthState | null>(null);
  const [failed, setFailed] = useState(false);

  const refresh = useCallback(() => {
    return api
      .authState()
      .then((s) => {
        setFailed(false);
        setAuth(s);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  // undefined: not asked yet; null: set up; otherwise the step to show.
  const [step, setStep] = useState<1 | 2 | 3 | null | undefined>(undefined);
  const loggedIn = auth?.logged_in === true;
  const askStep = useCallback(() => {
    api
      .setupStep()
      .then(setStep)
      .catch(() => setStep(null));
  }, []);
  useEffect(() => {
    if (loggedIn) askStep();
    else setStep(undefined);
  }, [loggedIn, askStep]);

  if (route.page === "chat" && route.view === "design") {
    return <DesignSheet />;
  }
  if (route.page === "chat" && route.view === "faces") return <FaceGallery />;
  if (!auth) {
    if (failed) return <OfflineScreen retry={refresh} />;
    return <main className="auth" />;
  }
  if (!auth.password_set) {
    return (
      <SetupFlow
        step={1}
        passwordStep={<AuthScreen mode="setup" embedded done={refresh} />}
        finished={() => undefined}
      />
    );
  }
  if (!auth.logged_in) return <AuthScreen mode="login" done={refresh} />;
  if (step === undefined) return <main className="auth" />;
  if (step !== null) {
    return (
      <SetupFlow
        step={step}
        passwordStep={null}
        finished={(id) => {
          go(`#/chat/${id}`);
          askStep();
        }}
      />
    );
  }
  if (route.page === "chat" && route.view === "live") {
    return (
      <LiveWindow
        thread={route.live?.thread ?? 0}
        source={route.live?.source ?? ""}
      />
    );
  }
  return (
    <>
      <Palette />
      <Tips />
      <Shell
        onLoggedOut={refresh}
        chat={(bot, thread, seq) => (
          <ChatView
            key={chatKey(bot.id, thread)}
            bot={bot}
            threadId={thread}
            seq={seq}
          />
        )}
        title={(bot, thread) => (
          <>
            <ChatTitle
              threadId={thread}
              switcher={(title) => (
                <ThreadSwitcher bot={bot} threadId={thread} title={title} />
              )}
              menu={
                <>
                  <span id={CONTEXT_SLOT} className="head-extra" />
                  <IconButton
                    icon={SquarePen}
                    label={t("threads.panel.new")}
                    onClick={() =>
                      void newThread(bot.id, thread).catch((e) =>
                        toast.problem(reasonOf(e)),
                      )
                    }
                  />
                  {thread === undefined ? null : (
                    <IconButton
                      icon={MonitorPlay}
                      label={t("threads.live.open")}
                      onClick={openLive}
                    />
                  )}
                  <BotDrawerButton />
                  {thread === undefined ? (
                    <IconButton
                      icon={LayoutTemplate}
                      label={t("pages.openDrawer")}
                      onClick={() => openPageDrawer(bot.id)}
                    />
                  ) : (
                    <ThreadMenu threadId={thread} />
                  )}
                </>
              }
            />
            {thread === undefined ? null : (
              <ThreadFilesDrawer bot={bot} threadId={thread} />
            )}
            <PageDrawer key={bot.id} threadId={thread} botId={bot.id} />
            <LiveDrawer threadId={thread} />
            <BotDrawer
              bot={bot}
              faceEditor={(b, close) => (
                <FaceDialog
                  face={b.face}
                  close={close}
                  save={(face) => {
                    close();
                    void saving(
                      () => api.updateBot(b.id, { face }),
                      t("shell.face"),
                    );
                  }}
                />
              )}
            />
          </>
        )}
        page={(view, bots) => {
          if (view === "now")
            return (
              <NowPage
                bots={bots}
                draw={(ask, about, decide) => (
                  <WaitingRow
                    card={ask.card}
                    turnId={ask.turn_id}
                    about={about}
                    onDecide={decide}
                  />
                )}
              />
            );
          if (view === "code") return <CodePage bots={bots} />;
          if (view === "activity") return <TasksPage bots={bots} tab="tasks" />;
          if (view === "usage") return <TasksPage bots={bots} tab="usage" />;
          if (view === "memory") return <MemoryRoute />;
          if (view === "pages")
            return (
              <PagesPage
                pageId={route.page === "chat" ? route.pageId : undefined}
                returnChat={
                  route.page === "chat" ? route.returnChat : undefined
                }
                bots={bots}
              />
            );
          if (view === "automation")
            return (
              <FlowsRoute
                bots={bots}
                chat={(bot, thread) => (
                  <ChatView
                    key={chatKey(bot.id, thread)}
                    bot={bot}
                    threadId={thread}
                  />
                )}
              />
            );
          if (view === "outputs") return <FilesPage bots={bots} />;
          if (view === "schedule") return <SchedulePage bots={bots} />;
          return null;
        }}
        manage={(item, sub, tabs) => (
          <ManageShell
            item={item}
            sub={sub}
            tabs={tabs}
            newBot={(p) => <NewDialog start="bot" {...p} />}
          />
        )}
      />
    </>
  );
}

export function App() {
  // the side panels this device dragged wider or narrower (ui/Splitter), on every page
  useSideWidths();
  return (
    <>
      <AppBody />
      <ToastHost />
    </>
  );
}
