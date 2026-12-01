import { useCallback, useEffect, useState } from "react";
import { AuthPage } from "./features/auth/AuthPage";
import { ChatTitle } from "./features/chat/ChatTitle";
import { ChatView } from "./features/chat/ChatView";
import { ManageShell } from "./features/manage/ManageShell";
import { Shell } from "./features/shell/Shell";
import { Search } from "./features/threads/Search";
import { ThreadList } from "./features/threads/ThreadList";
import { ThreadMenu } from "./features/threads/ThreadMenu";
import { type AuthState, api } from "./lib/api";

export function App() {
  const [auth, setAuth] = useState<AuthState | null>(null);
  const [failed, setFailed] = useState(false);

  const refresh = useCallback(() => {
    api
      .authState()
      .then((s) => {
        setFailed(false);
        setAuth(s);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(refresh, [refresh]);

  if (!auth) {
    return (
      <main className="auth">
        {failed ? <p className="error">連不上伺服器</p> : null}
      </main>
    );
  }
  if (!auth.password_set) return <AuthPage mode="setup" done={refresh} />;
  if (!auth.logged_in) return <AuthPage mode="login" done={refresh} />;
  return (
    <Shell
      onLoggedOut={refresh}
      rail={{
        search: ({ bots, close }) => <Search bots={bots} close={close} />,
        threads: ({ bot, thread, close }) => (
          <ThreadList bot={bot} current={thread} close={close} />
        ),
      }}
      chat={(bot, thread, seq) => (
        <ChatView
          key={`${bot.id}-${thread ?? 0}`}
          bot={bot}
          threadId={thread}
          seq={seq}
        />
      )}
      title={(_bot, thread) => (
        <ChatTitle
          threadId={thread}
          menu={thread === undefined ? null : <ThreadMenu threadId={thread} />}
        />
      )}
      manage={(item, sub) => <ManageShell item={item} sub={sub} />}
    />
  );
}
