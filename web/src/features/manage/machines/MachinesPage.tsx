import { HardDrive, Plus } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { onServerEvent } from "../../../lib/eventStream";
import {
  type Machine,
  type MachineList,
  machinesApi,
} from "../../../lib/machinesApi";
import { Button } from "../../../ui/Button";
import { EmptyState } from "../../../ui/EmptyState";
import { ErrorNote } from "../../../ui/ErrorNote";
import { Note } from "../../../ui/Note";
import { Page } from "../../../ui/Page";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { saving } from "../../../ui/toastStore";
import { AddMachineDialog } from "./AddMachineDialog";
import { DevicesCard } from "./DevicesCard";
import { EditMachineDialog } from "./EditMachineDialog";
import { MachineRow } from "./MachineRow";
import { needsMacSwitch, olderHands } from "./machines";
import { RemoveMachineDialog } from "./RemoveMachineDialog";
import { ScreenCard } from "./ScreenCard";

/** 管理 › 機器: the host and the hands (FR-mach-3～10), then the devices that signed in (FR-mach-17). */
export function MachinesPage() {
  useT();
  const [list, setList] = useState<MachineList | null>(null);
  const [failed, setFailed] = useState(false);
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<Machine | null>(null);
  const [removing, setRemoving] = useState<Machine | null>(null);

  const load = useCallback(async () => {
    try {
      setList(await machinesApi.list());
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }, []);
  useEffect(() => {
    void load();
    // a machine paired, went online or offline, or was changed on another page
    return onServerEvent((e) => {
      if (e.kind === "machine.changed") void load();
    });
  }, [load]);

  const hands = list?.machines.filter((m) => !m.is_host) ?? [];
  const older = olderHands(hands);
  const update = (ids: number[]) =>
    void saving(() => machinesApi.update(ids), t("machines.updateAsked")).then(
      () => load(),
    );
  return (
    <Page kind="settings" title={t("manage.machines")}>
      <Section
        title={t("machines.title")}
        hint={t("machines.handHint")}
        action={
          <Button size="sm" onClick={() => setAdding(true)}>
            <Plus size={16} />
            {t("machines.add")}
          </Button>
        }
      >
        {failed ? (
          <ErrorNote
            text={t("machines.loadFailed")}
            retry={() => void load()}
          />
        ) : null}
        {list === null && !failed ? <Skeleton /> : null}
        {older.count > 0 ? (
          <Note>
            <div className="machine-older">
              <span>
                {t("machines.olderLine", { n: older.count })}
                {older.cannot.length > 0
                  ? ` · ${t("machines.reinstall", { names: older.cannot.join("、") })}`
                  : ""}
              </span>
              {older.can.length > 0 ? (
                <Button size="sm" onClick={() => update(older.can)}>
                  {t("machines.updateAll")}
                </Button>
              ) : null}
            </div>
          </Note>
        ) : null}
        {list?.machines.map((m) => (
          <MachineRow
            key={m.id}
            machine={m}
            hostVersion={list.host_version}
            onEdit={() => setEditing(m)}
            onRemove={() => setRemoving(m)}
            onUpdate={() => update([m.id])}
            onInstalled={() => void load()}
            onRetryScreen={() =>
              void saving(
                () => machinesApi.screenRetry(m.id),
                t(
                  needsMacSwitch(m)
                    ? "machines.screenOpenedSettings"
                    : "machines.screenRetried",
                ),
              ).then(() => load())
            }
          />
        ))}
        {list && hands.length === 0 ? (
          <EmptyState icon={HardDrive} text={t("machines.empty")} />
        ) : null}
      </Section>
      <ScreenCard />
      <DevicesCard />
      {adding ? (
        <AddMachineDialog
          machines={list?.machines ?? []}
          onClose={() => setAdding(false)}
        />
      ) : null}
      {editing ? (
        <EditMachineDialog
          machine={editing}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            void load();
          }}
        />
      ) : null}
      {removing ? (
        <RemoveMachineDialog
          machine={removing}
          onClose={() => setRemoving(null)}
          onRemoved={() => {
            setRemoving(null);
            void load();
          }}
        />
      ) : null}
    </Page>
  );
}
