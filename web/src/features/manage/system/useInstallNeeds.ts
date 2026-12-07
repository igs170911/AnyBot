import { useState } from "react";
import { ApiError, api, type NeedsReport } from "../../../lib/api";

/** 「安裝」 what this computer lacks: busy while it runs, why it failed, and the command to run by hand when no
 * password window could be shown here. Used by 系統 › 這台電腦 and by the host's row in 機器. */
export function useInstallNeeds(onDone: (needs: NeedsReport) => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [command, setCommand] = useState<string | null>(null);

  async function install() {
    setBusy(true);
    setError(null);
    setCommand(null);
    try {
      const r = await api.installNeeds();
      onDone(r.needs);
      setCommand(r.command);
      if (r.failed) setError(r.failed);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : String(e));
    }
    setBusy(false);
  }

  return { busy, error, command, install };
}
