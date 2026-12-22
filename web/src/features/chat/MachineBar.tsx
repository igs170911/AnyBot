import { Check, ChevronDown, HardDrive } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { onServerEvent } from "../../lib/eventStream";
import { isEscape } from "../../lib/ime";
import {
  type Machine,
  machinesApi,
  type ThreadMachines,
} from "../../lib/machinesApi";
import { Button } from "../../ui/Button";
import { MENU, MenuItem } from "../../ui/Menu";
import { saving } from "../../ui/toastStore";
import { usePlacement } from "../../ui/usePlacement";
import "./machineBar.css";

/** The machine's name, with 「（離線）」 when it cannot be switched to. */
function labelOf(m: Machine): string {
  const shown = m.alias ? `${m.name} (${m.alias})` : m.name;
  return m.online ? shown : t("machines.chat.offline", { name: shown });
}

/**
 * 「在 ○○ 上」 above the input box (FR-mach-12): the machine this conversation
 * works on now; a click lists the machines and picks another. Nothing shows
 * while the host is the only machine.
 */
export function MachineBar({ threadId }: { threadId: number }) {
  useT();
  const [info, setInfo] = useState<ThreadMachines | null>(null);
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const pop = usePlacement<HTMLDivElement>(open, anchor, {
    side: "above",
    align: "start",
  });

  const load = useCallback(async () => {
    try {
      setInfo(await machinesApi.ofThread(threadId));
    } catch {
      setInfo(null);
    }
  }, [threadId]);
  useEffect(() => {
    void load();
    // the Bot switched (a line in the chat), or a machine came or went
    return onServerEvent((e) => {
      const here = e.kind === "chat.notice" && e.thread_id === threadId;
      if (here || e.kind === "machine.changed") void load();
    });
  }, [load, threadId]);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      const n = e.target as Node;
      if (!pop.current?.contains(n) && !anchor.current?.contains(n))
        setOpen(false);
    };
    const esc = (e: KeyboardEvent) => isEscape(e) && setOpen(false);
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open, pop]);

  if (!info || info.machines.length < 2) return null;
  const now = info.machines.find((m) => m.id === info.current);
  async function pick(m: Machine) {
    setOpen(false);
    if (m.id === info?.current) return;
    const done = await saving(
      () => machinesApi.switchThread(threadId, m.id),
      t("machines.chat.on", { name: m.alias || m.name }),
    );
    if (done) setInfo(done);
  }
  return (
    <div className="machine-bar">
      <Button
        ref={anchor}
        variant="ghost"
        size="sm"
        aria-haspopup="menu"
        aria-expanded={open}
        title={t("machines.chat.pick")}
        onClick={() => setOpen(!open)}
      >
        <HardDrive size={16} />
        {t("machines.chat.on", { name: now?.alias || now?.name || "" })}
        <ChevronDown size={16} />
      </Button>
      {open ? (
        <div className={MENU} role="menu" ref={pop}>
          {info.machines.map((m) => (
            <MenuItem
              key={m.id}
              icon={m.id === info.current ? Check : HardDrive}
              label={labelOf(m)}
              disabled={!m.online}
              onSelect={() => void pick(m)}
            />
          ))}
        </div>
      ) : null}
    </div>
  );
}
