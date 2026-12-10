import { Download } from "lucide-react";
import { useState } from "react";
import { useT } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { TextField } from "../../../ui/TextField";
import "./needs.css";

/** The computer's password for 「安裝」 when no password window can be shown here; `wrong` is why the last one
 * was refused. */
export function NeedsPassword({
  busy,
  wrong,
  onInstall,
}: {
  busy: boolean;
  wrong: string | null;
  onInstall: (password: string) => void;
}) {
  const t = useT();
  const [password, setPassword] = useState("");
  return (
    <form
      className="needs-command"
      data-testid="needs-password"
      onSubmit={(e) => {
        e.preventDefault();
        if (!password) return;
        onInstall(password);
        setPassword("");
      }}
    >
      <p className="sub">{t("system.needs.passwordHint")}</p>
      <div className="needs-command-row">
        <TextField
          type="password"
          autoComplete="off"
          aria-label={t("system.needs.password")}
          placeholder={t("system.needs.password")}
          value={password}
          error={wrong ?? undefined}
          onChange={(e) => setPassword(e.target.value)}
        />
        <Button size="sm" type="submit" disabled={busy || !password}>
          <Download size={16} />
          {busy ? t("system.needs.installing") : t("system.needs.install")}
        </Button>
      </div>
    </form>
  );
}
