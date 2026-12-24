import { LogIn, Pencil, Plug, Plus, Trash2, Zap } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Bot, type McpServer } from "../../../lib/api";
import type { SignInFor } from "../../../lib/api/mcp";
import { onServerEvent } from "../../../lib/eventStream";
import { secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { StatusPill } from "../../../ui/StatusPill";
import { Toggle } from "../../../ui/Toggle";
import { reasonOf, toast } from "../../../ui/toastStore";
import { AppsDialog } from "./AppsDialog";
import { McpDialog } from "./McpDialog";
import { type McpResult, McpTools } from "./McpTools";
import { appOf } from "./mcpApps";
import { failText, secretIds } from "./mcpForm";
import { SignInDialog } from "./SignInDialog";

/** The code of a server that wants the person to sign in. */
const SIGN_IN = "mcp_sign_in";

/** Where a server connects to: its command with arguments, or its address. */
export function where(s: McpServer): string {
  return s.transport === "stdio" ? [s.command, ...s.args].join(" ") : s.url;
}

function status(s: McpServer, testing: boolean) {
  if (testing)
    return <StatusPill status="running">{t("mcp.testing")}</StatusPill>;
  const st = s.status;
  if (st.state === "connected")
    return (
      <StatusPill status="ok">{t("mcp.tools", { n: st.tools })}</StatusPill>
    );
  if (st.state === "failed")
    return <StatusPill status="error">{failText(st)}</StatusPill>;
  return <StatusPill status="untested">{t("mcp.idle")}</StatusPill>;
}

/** 「MCP 連線」: the outside MCP servers, which Bots get them, and a way to test each. */
export function McpSection() {
  const tr = useT();
  const [list, setList] = useState<McpServer[] | null>(null);
  const [bots, setBots] = useState<Bot[]>([]);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState<McpServer | "new" | null>(null);
  const [asking, setAsking] = useState<McpServer | null>(null);
  const [apps, setApps] = useState(false);
  const [signing, setSigning] = useState<{
    what: SignInFor;
    label: string;
  } | null>(null);
  const [testing, setTesting] = useState<number | null>(null);
  const [shown, setShown] = useState<{
    name: string;
    result: McpResult;
  } | null>(null);

  const reload = useCallback(async () => {
    try {
      setList(await api.mcp.list());
      setBots((await api.bots()).filter((b) => b.kind === "bot"));
      setError("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("mcp.loadFailed"));
    }
  }, []);
  useEffect(() => {
    void reload();
    return onServerEvent((e) => {
      if (e.kind === "mcp.changed") void reload();
    });
  }, [reload]);

  const signIn = (s: Pick<McpServer, "id" | "name">) =>
    setSigning({ what: { id: s.id }, label: s.name });

  const test = async (s: Pick<McpServer, "id" | "name">) => {
    setTesting(s.id);
    let result: McpResult;
    try {
      result = { tools: (await api.mcp.test(s.id)).tools };
    } catch (e) {
      if (e instanceof ApiError && e.code === SIGN_IN) {
        setTesting(null);
        void reload();
        return signIn(s);
      }
      result = { error: reasonOf(e) };
    }
    setTesting(null);
    setShown({ name: s.name, result });
    void reload();
  };

  const turn = async (s: McpServer, on: boolean) => {
    try {
      await api.mcp.change(s.id, { enabled: on });
      await reload();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };

  const remove = async (s: McpServer) => {
    setAsking(null);
    try {
      await api.mcp.remove(s.id);
    } catch (e) {
      toast.failed(reasonOf(e));
      return;
    }
    // the secrets kept for it go with it
    for (const id of [...secretIds(s.env), ...secretIds(s.headers)])
      await secretsApi.remove(id).catch(() => {});
    toast.saved(t("mcp.deleted", { name: s.name }));
    void reload();
  };

  const names = (s: McpServer) =>
    bots
      .filter((b) => s.bots.includes(b.id))
      .map((b) => b.name)
      .join(tr("common.comma"));

  const add = (
    <div className="mcp-adds">
      <Button variant="primary" onClick={() => setApps(true)}>
        <Plug size={16} aria-hidden="true" />
        {tr("mcp.connect")}
      </Button>
      <Button onClick={() => setEditing("new")}>
        <Plus size={16} aria-hidden="true" />
        {tr("mcp.add")}
      </Button>
    </div>
  );
  const empty = list !== null && list.length === 0;
  return (
    <Section title={tr("mcp.title")} action={list && !empty ? add : undefined}>
      {error ? <ErrorNote text={error} retry={() => void reload()} /> : null}
      {!list && !error ? <Skeleton rows={2} /> : null}
      {empty ? (
        <EmptyState icon={Plug} text={tr("mcp.empty")} action={add} />
      ) : null}
      {(list ?? []).map((s) => (
        <ListRow
          key={s.id}
          icon={appOf(s)?.icon ?? Plug}
          title={s.name}
          meta={[
            where(s),
            s.bots.length > 0
              ? tr("mcp.toBots", { names: names(s) })
              : tr("mcp.noBots"),
          ]}
          status={status(s, testing === s.id)}
          actions={
            <RowActions
              toggle={
                <Toggle
                  label={tr(s.enabled ? "mcp.on" : "mcp.off", { name: s.name })}
                  on={s.enabled}
                  onChange={(on) => void turn(s, on)}
                />
              }
              primary={
                s.status.code === SIGN_IN
                  ? {
                      icon: LogIn,
                      label: tr("mcp.signIn.go"),
                      onClick: () => signIn(s),
                    }
                  : {
                      icon: Pencil,
                      label: tr("mcp.edit"),
                      onClick: () => setEditing(s),
                    }
              }
              items={[
                ...(s.status.code === SIGN_IN
                  ? [
                      {
                        icon: Pencil,
                        label: tr("mcp.edit"),
                        onSelect: () => setEditing(s),
                      },
                    ]
                  : []),
                {
                  icon: Zap,
                  label: tr("mcp.test"),
                  onSelect: () => void test(s),
                },
                {
                  icon: Trash2,
                  label: tr("mcp.delete"),
                  danger: true,
                  onSelect: () => setAsking(s),
                },
              ]}
            />
          }
        />
      ))}
      {apps ? (
        <AppsDialog
          servers={list ?? []}
          onClose={() => setApps(false)}
          onPick={(app, id) => {
            setApps(false);
            setSigning({
              what: id ? { id } : { name: app.key, url: app.url },
              label: app.label,
            });
          }}
        />
      ) : null}
      {signing ? (
        <SignInDialog
          {...signing}
          bots={bots}
          onClose={() => {
            setSigning(null);
            void reload();
          }}
        />
      ) : null}
      {editing ? (
        <McpDialog
          server={editing === "new" ? null : editing}
          bots={bots}
          onClose={() => setEditing(null)}
          onSaved={(id, name) => {
            setEditing(null);
            void test({ id, name });
          }}
        />
      ) : null}
      {asking ? (
        <Dialog
          title={tr("mcp.deleteAsk", { name: asking.name })}
          onClose={() => setAsking(null)}
          confirm={{
            label: tr("mcp.delete"),
            variant: "danger",
            onClick: () => void remove(asking),
          }}
        >
          <p className="sub">{tr("mcp.deleteBody")}</p>
        </Dialog>
      ) : null}
      {shown ? (
        <McpTools
          name={shown.name}
          result={shown.result}
          onClose={() => setShown(null)}
        />
      ) : null}
    </Section>
  );
}
