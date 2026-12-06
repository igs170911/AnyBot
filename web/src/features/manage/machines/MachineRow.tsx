import {
  Download,
  HardDrive,
  Monitor,
  Pencil,
  RotateCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { t, useT } from "../../../i18n";
import type { Machine } from "../../../lib/machinesApi";
import { lacksNote } from "../../../lib/needs";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { StatusPill } from "../../../ui/StatusPill";
import {
  facts,
  needsMacSwitch,
  screenNote,
  screenNotReady,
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
}: {
  machine: Machine;
  hostVersion: string;
  onEdit: () => void;
  onRemove: () => void;
  onRetryScreen: () => void;
  onUpdate: () => void;
}) {
  useT();
  const s = state(machine, hostVersion);
  const note = screenNote(machine);
  const lacks = lacksNote(machine.caps?.needs, machine.is_host);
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
              ...(screenNotReady(machine) && machine.online
                ? [
                    needsMacSwitch(machine)
                      ? {
                          icon: ShieldCheck,
                          label: t("machines.screenOpenSettings"),
                          onSelect: onRetryScreen,
                        }
                      : {
                          icon: RotateCw,
                          label: t("machines.screenRetry"),
                          onSelect: onRetryScreen,
                        },
                  ]
                : []),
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
        <p className="machine-add-hint machine-screen-note">{note}</p>
      ) : null}
      {lacks ? (
        <p className="machine-add-hint machine-screen-note" data-testid="lacks">
          {lacks}
        </p>
      ) : null}
    </>
  );
}
