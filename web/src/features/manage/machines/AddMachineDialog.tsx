import { Copy, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";
import {
  type Machine,
  machinesApi,
  type PairCode,
} from "../../../lib/machinesApi";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { ErrorNote } from "../../../ui/ErrorNote";
import { toast } from "../../../ui/toastStore";
import "./machines.css";

/**
 * 加一台 (FR-mach-4): a pairing code and the command to paste on the other
 * computer; it says so when a machine that was not there before comes in.
 */
export function AddMachineDialog({
  machines,
  onClose,
}: {
  /** The machines now; one that shows up after the dialog opened is the new one. */
  machines: Machine[];
  onClose: () => void;
}) {
  useT();
  const [known] = useState(() => machines.map((m) => m.id));
  const [pair, setPair] = useState<PairCode | null>(null);
  const [failed, setFailed] = useState(false);

  const make = useCallback(async () => {
    setFailed(false);
    try {
      setPair(await machinesApi.pairCode());
    } catch {
      setFailed(true);
    }
  }, []);
  useEffect(() => {
    void make();
  }, [make]);

  const joined = machines.find((m) => !known.includes(m.id));
  async function copy() {
    if (pair && (await copyText(pair.command)))
      toast.saved(t("machines.copied"));
  }

  return (
    <Dialog
      title={t("machines.addTitle")}
      onClose={onClose}
      footer={
        <Button variant="primary" onClick={onClose}>
          {t("machines.done")}
        </Button>
      }
    >
      {failed ? (
        <ErrorNote text={t("machines.codeFailed")} retry={() => void make()} />
      ) : null}
      {pair ? (
        <div className="machine-add">
          <p>{t("machines.addStep")}</p>
          <code className="machine-command">{pair.command}</code>
          <div className="machine-add-row">
            <Button size="sm" onClick={() => void copy()}>
              <Copy size={16} />
              {t("machines.copy")}
            </Button>
            <Button size="sm" onClick={() => void make()}>
              <RefreshCw size={16} />
              {t("machines.again")}
            </Button>
          </div>
          <p className="machine-add-hint">
            {t("machines.code")} {pair.code} · {t("machines.valid")}
          </p>
          <p role="status" className="machine-add-hint">
            {joined
              ? t("machines.joined", { name: joined.name })
              : t("machines.waiting")}
          </p>
        </div>
      ) : null}
    </Dialog>
  );
}
