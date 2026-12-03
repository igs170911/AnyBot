import { Bot, Inbox } from "lucide-react";
import { useState } from "react";
import { useT } from "../i18n";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { Disclosure } from "./Disclosure";
import { EmptyState } from "./EmptyState";
import { ErrorNote } from "./ErrorNote";
import { FieldRow } from "./FieldRow";
import { ListRow } from "./ListRow";
import { Section } from "./Section";
import { Skeleton } from "./Skeleton";
import { StatusPill } from "./StatusPill";
import { Tag } from "./Tag";
import { TileCard } from "./TileCard";

/** The `#/design` samples of the section, row and state components. */
export function DesignParts() {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <section className="ds-card ds-wide">
      <h2>{t("ui.design.partsA")}</h2>
      <Section
        title={t("ui.design.sampleSection")}
        hint={t("ui.design.sampleHint")}
        action={<Button size="sm">{t("ui.design.sampleAction")}</Button>}
      >
        <FieldRow label={t("ui.design.fieldPlain")}>
          <span>{t("ui.design.control")}</span>
        </FieldRow>
        <FieldRow label={t("ui.design.fieldInherit")} mode="inherit">
          <span>{t("ui.design.control")}</span>
        </FieldRow>
        <FieldRow label={t("ui.design.fieldOwn")} mode="own">
          <span>{t("ui.design.control")}</span>
        </FieldRow>
      </Section>
      <ListRow
        icon={Bot}
        title={t("ui.design.rowTitle")}
        meta={[t("ui.design.rowMeta1"), t("ui.design.rowMeta2")]}
        status={<StatusPill status="ok">{t("ui.design.ok")}</StatusPill>}
        time={t("ui.design.rowTime")}
      />
      <div className="ds-row">
        <TileCard name={t("ui.design.tileName")} onClick={() => undefined}>
          <Bot size={20} aria-hidden="true" />
        </TileCard>
        <Tag>{t("ui.design.tag")}</Tag>
      </div>
      <Disclosure title={t("ui.design.disclosure")}>
        {t("ui.design.disclosureBody")}
      </Disclosure>
      <EmptyState icon={Inbox} text={t("ui.design.emptyText")} />
      <Skeleton rows={2} />
      <ErrorNote text={t("ui.design.errorText")} retry={() => undefined} />
      <div className="ds-row">
        <Button onClick={() => setOpen(true)}>
          {t("ui.design.openDialog")}
        </Button>
      </div>
      {open ? (
        <Dialog
          title={t("ui.design.dialogTitle")}
          onClose={() => setOpen(false)}
          confirm={{
            label: t("ui.design.delete"),
            variant: "danger",
            onClick: () => setOpen(false),
          }}
        >
          <p className="sub">{t("ui.design.dialogBody")}</p>
        </Dialog>
      ) : null}
    </section>
  );
}
