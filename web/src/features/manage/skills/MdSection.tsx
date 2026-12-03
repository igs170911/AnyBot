import { useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { Section } from "../../../ui/Section";
import { TextArea } from "../../../ui/TextArea";
import { saving } from "../../../ui/toastStore";

/** SKILL.md as text: edit it and 「存新版」 keeps it as the next version (FR-skill-4). */
export function MdSection({
  id,
  onSaved,
}: {
  id: number;
  onSaved: () => void;
}) {
  const tr = useT();
  const [saved, setSaved] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    api
      .skillFile(id, "SKILL.md")
      .then((f) => {
        if (!live) return;
        setSaved(f.text ?? "");
        setText(f.text ?? "");
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [id]);

  const save = async () => {
    setBusy(true);
    try {
      if (await saving(() => api.editSkillMd(id, text))) onSaved();
    } finally {
      setBusy(false);
    }
  };
  return (
    <Section
      title={tr("skills.detail.mdTitle")}
      action={
        <Button
          variant="primary"
          size="sm"
          disabled={busy || saved === null || text === saved}
          onClick={() => void save()}
        >
          {tr("skills.detail.saveNew")}
        </Button>
      }
    >
      <TextArea
        className="sk-md"
        aria-label={tr("skills.detail.mdLabel")}
        value={text}
        spellCheck={false}
        onChange={(e) => setText(e.target.value)}
      />
    </Section>
  );
}
