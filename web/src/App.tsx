import { useCallback, useEffect, useState } from "react";
import { AuthPage } from "./features/auth/AuthPage";
import { ChatView } from "./features/chat/ChatView";
import { ManageShell } from "./features/manage/ManageShell";
import { Shell } from "./features/shell/Shell";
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
      chat={(bot) => <ChatView key={bot.id} bot={bot} />}
      manage={(item, sub) => <ManageShell item={item} sub={sub} />}
    />
  );
}
