import { useState } from "react";
import { ApiError, api, type NeedsReport } from "../../../lib/api";

/** 「安裝」 what this computer lacks: busy while it runs, why it failed, the password to ask for (sudo here, with
 * no password window) and the command to run by hand instead. Used by 系統 › 這台電腦 and by the host's row in
 * 機器. A wrong password comes back as a 400 and is shown on the password field. */
export function useInstallNeeds(onDone: (needs: NeedsReport) => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [command, setCommand] = useState<string | null>(null);
  const [needsPassword, setNeedsPassword] = useState(false);
  const [wrong, setWrong] = useState<string | null>(null);

  async function install(withPassword?: string) {
    setBusy(true);
    setError(null);
    setWrong(null);
    try {
      const r = await api.installNeeds(withPassword);
      onDone(r.needs);
      setCommand(r.command);
      setNeedsPassword(r.needs_password === true);
      if (r.failed) setError(r.failed);
    } catch (e) {
      if (e instanceof ApiError && e.status === 400) {
        setWrong(e.message);
      } else {
        setError(e instanceof ApiError ? e.message : String(e));
      }
    }
    setBusy(false);
  }

  return { busy, error, command, needsPassword, wrong, install };
}
