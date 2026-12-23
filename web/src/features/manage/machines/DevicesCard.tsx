import { LogOut, Monitor, Smartphone } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { type DeviceRow, machinesApi } from "../../../lib/machinesApi";
import { deviceLabel } from "../../../lib/notifyCore";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { saving } from "../../../ui/toastStore";
import { ago } from "../security/secrets";

const HANDHELD = /iPhone|iPad|iPod|Android/;

/** Its own name, or the system and browser it signed in with. */
function nameOf(d: DeviceRow): string {
  return (
    d.name ||
    (d.user_agent
      ? deviceLabel(d.user_agent, false, t("machines.devices.unknown"))
      : t("machines.devices.unknown"))
  );
}

/** 登入過的裝置 (FR-mach-17): sign one out, or all of them. */
export function DevicesCard() {
  useT();
  const [list, setList] = useState<DeviceRow[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [asking, setAsking] = useState<DeviceRow | "all" | null>(null);

  const load = useCallback(async () => {
    try {
      setList(await machinesApi.devices());
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }, []);
  useEffect(() => {
    void load();
  }, [load]);

  async function confirm() {
    const target = asking;
    setAsking(null);
    if (target === null) return;
    const done = await saving(async () => {
      if (target === "all") await machinesApi.signOutAll();
      else await machinesApi.signOut(target.id);
      return true;
    });
    // signing out the one in use (or everyone) ends this page's session too
    if (done && (target === "all" || target.current)) {
      window.location.reload();
      return;
    }
    void load();
  }

  return (
    <Section
      title={t("machines.devices.title")}
      action={
        list && list.length > 0 ? (
          <Button size="sm" onClick={() => setAsking("all")}>
            <LogOut size={16} />
            {t("machines.devices.signOutAll")}
          </Button>
        ) : undefined
      }
    >
      {failed ? (
        <ErrorNote
          text={t("machines.devices.loadFailed")}
          retry={() => void load()}
        />
      ) : null}
      {list?.length === 0 ? (
        <EmptyState icon={Smartphone} text={t("machines.devices.empty")} />
      ) : null}
      {list?.map((d) => (
        <ListRow
          key={d.id}
          icon={HANDHELD.test(d.user_agent) ? Smartphone : Monitor}
          title={
            d.current
              ? `${nameOf(d)} · ${t("machines.devices.current")}`
              : nameOf(d)
          }
          meta={[
            d.ip ? t("machines.devices.ip", { ip: d.ip }) : undefined,
            t("machines.devices.lastUsed", { time: ago(d.last_seen_ms) }),
          ]}
          actions={
            <RowActions
              primary={{
                icon: LogOut,
                label: t("machines.devices.signOut"),
                onClick: () => setAsking(d),
              }}
            />
          }
        />
      ))}
      {asking ? (
        <Dialog
          title={
            asking === "all"
              ? t("machines.devices.signOutAllTitle")
              : t("machines.devices.signOutTitle", { name: nameOf(asking) })
          }
          onClose={() => setAsking(null)}
          confirm={{
            label: t("machines.devices.signOut"),
            variant: "danger",
            onClick: () => void confirm(),
          }}
        >
          <p>
            {asking === "all"
              ? t("machines.devices.signOutAllBody")
              : t("machines.devices.signOutBody")}
          </p>
        </Dialog>
      ) : null}
    </Section>
  );
}
