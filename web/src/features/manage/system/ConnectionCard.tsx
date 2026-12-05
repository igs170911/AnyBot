import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { ApiError, api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { TextField } from "../../../ui/TextField";
import { toast } from "../../../ui/toastStore";
import { PasswordDialog } from "./PasswordDialog";
import "./connection.css";

type Bind = "0.0.0.0" | "127.0.0.1";
type Wanted = { port: number; bind: Bind };
type Running = { port: number | null; bind: string | null };

/** 「連線」: the port and address AnyBot listens on, and the password (FR-set-17, 18). */
export function ConnectionCard() {
  const t = useT();
  const [wanted, setWanted] = useState<Wanted | null>(null);
  const [running, setRunning] = useState<Running>({ port: null, bind: null });
  const [port, setPort] = useState("");
  const [error, setError] = useState("");
  const [changing, setChanging] = useState(false);

  const load = useCallback(() => {
    Promise.all([
      api.getSetting("server.port"),
      api.getSetting("server.bind"),
      api.runtime(),
    ])
      .then(([p, b, run]) => {
        const next: Wanted = {
          port: Number(p.value),
          bind: b.value === "127.0.0.1" ? "127.0.0.1" : "0.0.0.0",
        };
        setWanted(next);
        setPort(String(next.port));
        setRunning({ port: run.port, bind: run.bind });
      })
      .catch(() => setError(t("system.theme.loadFailed")));
  }, [t]);
  useEffect(load, [load]);
  useSettingSync((c) => c.key.startsWith("server."), load);

  async function put(key: string, value: number | string, next: Wanted) {
    setError("");
    try {
      await api.putSetting(key, value);
      setWanted(next);
      toast.saved();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("system.conn.failed"));
    }
  }

  function savePort() {
    if (!wanted || port === String(wanted.port)) return;
    void put("server.port", Number(port), { ...wanted, port: Number(port) });
  }

  // the saved values wait for a restart; a taken port shows here too
  const laterPort =
    wanted && running.port !== null && running.port !== wanted.port
      ? t("system.conn.laterPort", { now: running.port, next: wanted.port })
      : "";
  const laterBind =
    wanted && running.bind !== null && running.bind !== wanted.bind
      ? t("system.conn.later")
      : "";
  return (
    <Section title={t("system.conn.title")}>
      {wanted && (
        <>
          <FieldRow label={t("system.conn.port")}>
            <div className="conn-port">
              <TextField
                type="number"
                inputMode="numeric"
                aria-label={t("system.conn.port")}
                value={port}
                error={error || undefined}
                onChange={(e) => setPort(e.target.value)}
                onBlur={savePort}
                onKeyDown={(e) => e.key === "Enter" && savePort()}
              />
              {laterPort && <span className="sub">{laterPort}</span>}
            </div>
          </FieldRow>
          <FieldRow label={t("system.conn.bind")}>
            <div className="conn-port">
              <Segmented
                label={t("system.conn.bind")}
                value={wanted.bind}
                options={[
                  { value: "0.0.0.0", label: t("system.conn.lan") },
                  { value: "127.0.0.1", label: t("system.conn.local") },
                ]}
                onChange={(b: Bind) =>
                  void put("server.bind", b, { ...wanted, bind: b })
                }
              />
              {laterBind && <span className="sub">{laterBind}</span>}
            </div>
          </FieldRow>
        </>
      )}
      <FieldRow label={t("system.conn.password")}>
        <Button onClick={() => setChanging(true)}>
          {t("system.conn.change")}
        </Button>
      </FieldRow>
      {changing && <PasswordDialog onClose={() => setChanging(false)} />}
    </Section>
  );
}
