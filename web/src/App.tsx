import { useCallback, useEffect, useState } from "react";
import { FaceGallery } from "./avatar/FaceGallery";
import { AuthScreen } from "./features/auth/AuthScreen";
import { BotDrawer, BotDrawerButton } from "./features/botdrawer/BotDrawer";
import { openBotDrawer } from "./features/botdrawer/drawerStore";
import { LiveDrawer } from "./features/browserlive/LiveDrawer";
import { ChatTitle } from "./features/chat/ChatTitle";
import { ChatView } from "./features/chat/ChatView";
import { CONTEXT_SLOT } from "./features/chat/ContextChip";
import { makeChatKey } from "./features/chat/chatKey";
import { FilesPage } from "./features/files/FilesPage";
import { ThreadFilesDrawer } from "./features/files/ThreadFilesDrawer";
import { FaceDialog } from "./features/manage/bots/FaceDialog";
import { ManageShell } from "./features/manage/ManageShell";
import { MemoryRoute } from "./features/memory/MemoryRoute";
import { Palette } from "./features/palette/Palette";
import { OfflineScreen } from "./features/pwa/OfflineScreen";
import { SetupFlow } from "./features/setup/SetupFlow";
import { Shell } from "./features/shell/Shell";
import { TasksPage } from "./features/tasks/TasksPage";
import { Search } from "./features/threads/Search";
import { ThreadMenu } from "./features/threads/ThreadMenu";
import { ThreadSwitcher } from "./features/threads/ThreadSwitcher";
import { Tips } from "./features/tips/Tips";
import { t } from "./i18n";
import { type AuthState, api } from "./lib/api";
import { go, useRoute } from "./lib/router";
import { DesignSheet } from "./ui/DesignSheet";
import { ToastHost } from "./ui/Toast";
import { saving } from "./ui/toastStore";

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
  return (
    <>
      <Palette />
      <Tips />
      <Shell
        onLoggedOut={refresh}
        rail={{
          search: ({ bots, close }) => <Search bots={bots} close={close} />,
        }}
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
                <ThreadSwitcher
                  bot={bot}
                  threadId={thread}
                  title={title}
                  onBot={openBotDrawer}
                />
              )}
              menu={
                <>
                  <span id={CONTEXT_SLOT} className="head-extra" />
                  <BotDrawerButton />
                  {thread === undefined ? null : (
                    <ThreadMenu threadId={thread} />
                  )}
                </>
              }
            />
            {thread === undefined ? null : (
              <ThreadFilesDrawer bot={bot} threadId={thread} />
            )}
            {thread === undefined ? null : <LiveDrawer threadId={thread} />}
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
          if (view === "activity") return <TasksPage bots={bots} tab="tasks" />;
          if (view === "usage") return <TasksPage bots={bots} tab="usage" />;
          if (view === "memory") return <MemoryRoute />;
          if (view === "outputs") return <FilesPage bots={bots} />;
          return null;
        }}
        manage={(item, sub) => <ManageShell item={item} sub={sub} />}
      />
    </>
  );
}

export function App() {
  return (
    <>
      <AppBody />
      <ToastHost />
    </>
  );
}
