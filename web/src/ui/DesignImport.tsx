import { useState } from "react";
import { useT } from "../i18n";
import type { ImportPreview, ImportReport } from "../lib/api";
import { Button } from "./Button";
import { ImportDialog } from "./ImportDialog";
import { ImportPreviewView, ImportReportView } from "./importViews";

const PREVIEW: ImportPreview = {
  folder: "/home/me/AnyBot-copy",
  screen_end: null,
  key_found: true,
  bots: 3,
  groups: 0,
  providers: 4,
  keys: 3,
  keys_locked: [],
  threads: 3,
  messages: 58,
  memories: 2,
  skills: 3,
  vault: 0,
  vault_locked: false,
  pages: 5,
  orphan_pages: 4,
  mcp: 4,
  other: [],
  rules: 2,
  permission_switches: ["direct_mode"],
  chatgpt: false,
  skipped: [{ name: "browser", bytes: 170_000_000, why: "browser_keys" }],
  already: {},
};

const REPORT: ImportReport = {
  counts: {
    bots: 3,
    threads: 3,
    messages: 58,
    providers: 4,
    keys: 3,
    pages: 5,
  },
  already: {},
  keys_locked: [],
  reused: [],
  unknown_services: [],
  skills_pending: [{ id: 1, name: "notes-helper" }],
  skills_refused: [],
  secrets_refused: [],
  rules: 2,
  switches: [],
  relogin: true,
  chatgpt: false,
  groups: 0,
  left: [],
  files: [],
};

/** The `#/design` samples of 從舊版匯入: the preview, the report and the dialog. */
export function DesignImport() {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <section className="ds-card">
      <h2>{t("oldImport.title")}</h2>
      <Button onClick={() => setOpen(true)}>{t("oldImport.open")}</Button>
      <ImportPreviewView p={PREVIEW} />
      <ImportReportView r={REPORT} onSkill={() => undefined} />
      {open ? <ImportDialog onClose={() => setOpen(false)} /> : null}
    </section>
  );
}
