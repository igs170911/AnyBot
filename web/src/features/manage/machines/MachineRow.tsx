import {
  Download,
  HardDrive,
  Monitor,
  Pencil,
  RotateCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import type { Machine } from "../../../lib/machinesApi";
import { lacksNote } from "../../../lib/needs";
import { Button } from "../../../ui/Button";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { StatusPill } from "../../../ui/StatusPill";
import { NeedsCommand } from "../system/NeedsCommand";
import { NeedsPassword } from "../system/NeedsPassword";
import { useInstallNeeds } from "../system/useInstallNeeds";
import {
  facts,
  needsMacSwitch,
  screenNote,
  seen,
  state,
  titleOf,
} from "./machines";

/** One machine: what it can do, whether it is online, and rename or remove. */
export function MachineRow({
  machine,
  hostVersion,
  onEdit,
  onRemove,
  onRetryScreen,
  onUpdate,
  onInstalled,
}: {
  machine: Machine;
  hostVersion: string;
  onEdit: () => void;
  onRemove: () => void;
  /** Get the screen tool ready again; resolves when it answered (a download can take a while). */
  onRetryScreen: () => Promise<void>;
  onUpdate: () => void;
  /** What this computer lacks was installed (or tried): read the list again. */
  onInstalled: () => void;
}) {
  useT();
  const s = state(machine, hostVersion);
  const note = screenNote(machine);
  const lacks = lacksNote(machine.caps?.needs, machine.is_host);
  const installer = useInstallNeeds(onInstalled);
  const [trying, setTrying] = useState(false);
  async function retry() {
    setTrying(true);
    await onRetryScreen();
    setTrying(false);
  }
  return (
    <>
      <ListRow
        icon={machine.is_host ? Monitor : HardDrive}
        title={titleOf(machine)}
        meta={[...facts(machine), seen(machine)]}
        status={<StatusPill status={s.status}>{s.label}</StatusPill>}
        actions={
          <RowActions
            primary={{
              icon: Pencil,
              label: t("machines.edit"),
              onClick: onEdit,
            }}
            items={[
              ...(machine.can_update && !machine.updating
                ? [
                    {
                      icon: Download,
                      label: t("machines.update"),
                      onSelect: onUpdate,
                    },
                  ]
                : []),
              ...(machine.is_host
                ? []
                : [
                    {
                      icon: Trash2,
                      label: t("machines.remove"),
                      onSelect: onRemove,
                      danger: true,
                    },
                  ]),
            ]}
          />
        }
      />
      {note ? (
        <div className="machine-screen-note machine-lacks">
          <p className="machine-add-hint">{note}</p>
          {machine.online ? (
            <Button size="sm" disabled={trying} onClick={() => void retry()}>
              {needsMacSwitch(machine) ? (
                <ShieldCheck size={16} />
              ) : (
                <RotateCw size={16} />
              )}
              {t(
                needsMacSwitch(machine)
                  ? "machines.screenOpenSettings"
                  : "machines.screenRetry",
              )}
            </Button>
          ) : null}
        </div>
      ) : null}
      {lacks ? (
        <div className="machine-screen-note machine-lacks">
          <p className="machine-add-hint" data-testid="lacks">
            {lacks}
          </p>
          {machine.is_host ? (
            <Button
              size="sm"
              disabled={installer.busy}
              onClick={() => void installer.install()}
              data-testid="install-needs"
            >
              <Download size={16} />
              {installer.busy
                ? t("system.needs.installing")
                : t("system.needs.install")}
            </Button>
          ) : null}
        </div>
      ) : null}
      {installer.error ? (
        <div className="machine-screen-note">
          <ErrorNote
            text={t("system.needs.failed", { why: installer.error })}
            retry={() => void installer.install()}
          />
        </div>
      ) : null}
      {installer.needsPassword ? (
        <div className="machine-screen-note">
          <NeedsPassword
            busy={installer.busy}
            wrong={installer.wrong}
            onInstall={(p) => void installer.install(p)}
          />
        </div>
      ) : null}
      {installer.command ? (
        <div className="machine-screen-note">
          <NeedsCommand
            command={installer.command}
            orTerminal={installer.needsPassword}
          />
        </div>
      ) : null}
    </>
  );
}
