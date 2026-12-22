import { Bot, Copy, Inbox, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { useT } from "../i18n";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { DiffLines } from "./DiffLines";
import { Disclosure } from "./Disclosure";
import { Dot } from "./Dot";
import { Drawer } from "./Drawer";
import { EmptyState } from "./EmptyState";
import { ErrorNote } from "./ErrorNote";
import { FieldRow } from "./FieldRow";
import { FilterBar } from "./FilterBar";
import { IconButton } from "./IconButton";
import { ListRow } from "./ListRow";
import { MemoryLinkCard } from "./MemoryLinkCard";
import { Note } from "./Note";
import { NoteEditDialog } from "./NoteEditDialog";
import { NoteEditor } from "./NoteEditor";
import { RowActions } from "./RowActions";
import { RowButton } from "./RowButton";
import { SearchField } from "./SearchField";
import { Section } from "./Section";
import { Segmented } from "./Segmented";
import { Select } from "./Select";
import { Skeleton } from "./Skeleton";
import { SkillConfirm } from "./SkillConfirm";
import { ChangeList, FileText } from "./SkillFiles";
import { Slider } from "./Slider";
import { StatusPill } from "./StatusPill";
import { Tag } from "./Tag";
import { TextArea } from "./TextArea";
import { TextField } from "./TextField";
import { TileCard } from "./TileCard";

/** A long list for the sample of a Select with a search box. */
const ZONES = [
  "America/New_York",
  "Asia/Taipei",
  "Asia/Tokyo",
  "Europe/London",
  "Europe/Paris",
  "UTC",
];

/** The `#/design` samples of the section, row and state components. */
export function DesignParts() {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [noteOpen, setNoteOpen] = useState(false);
  const [note, setNote] = useState("");
  const [card, setCard] = useState(false);
  const [drawer, setDrawer] = useState<"normal" | "wide" | null>(null);
  const [pick, setPick] = useState("a");
  const [zone, setZone] = useState("Asia/Taipei");
  const [q, setQ] = useState("");
  const [seg, setSeg] = useState("all");
  const [level, setLevel] = useState(60);
  const options = [
    { value: "a", label: t("ui.design.optionA") },
    { value: "b", label: t("ui.design.optionB") },
    { value: "c", label: t("ui.design.optionC") },
    {
      value: "d",
      label: t("ui.design.optionD"),
      disabled: true,
      note: t("ui.design.optionDNote"),
    },
  ];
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
        actions={
          <RowActions
            primary={{
              icon: Pencil,
              label: t("ui.design.rowEdit"),
              onClick: () => undefined,
            }}
            items={[
              {
                icon: Copy,
                label: t("ui.design.rowCopy"),
                onSelect: () => undefined,
              },
              {
                icon: Trash2,
                label: t("ui.design.rowDelete"),
                onSelect: () => undefined,
                danger: true,
              },
            ]}
          />
        }
      />
      <h2>{t("ui.design.sampleForm")}</h2>
      <FilterBar
        selects={
          <Select
            label={t("ui.design.selectLabel")}
            value={pick}
            options={options}
            onChange={setPick}
          />
        }
        search={
          <SearchField
            label={t("ui.design.searchLabel")}
            value={q}
            onChange={setQ}
          />
        }
        tools={
          <>
            <IconButton
              icon={Copy}
              label={t("ui.design.rowCopy")}
              onClick={() => undefined}
            />
            <IconButton
              icon={Copy}
              className="float"
              label={t("ui.design.rowCopy")}
              onClick={() => undefined}
            />
          </>
        }
      />
      <div className="ds-narrow">
        <Select
          label={t("ui.design.selectSearchLabel")}
          value={zone}
          search
          options={ZONES.map((z) => ({ value: z, label: z }))}
          onChange={setZone}
        />
      </div>
      <div className="ds-narrow">
        <Segmented
          label={t("ui.design.segLabel")}
          value={seg}
          options={[
            { value: "all", label: t("ui.design.segAll") },
            { value: "some", label: t("ui.design.segSome") },
            { value: "none", label: t("ui.design.segNone") },
          ]}
          onChange={setSeg}
        />
      </div>
      <Slider
        aria-label={t("ui.design.sliderLabel")}
        min={0}
        max={100}
        value={level}
        onChange={(e) => setLevel(Number(e.target.value))}
      />
      <TextField
        aria-label={t("ui.design.textLabel")}
        placeholder={t("ui.design.textLabel")}
      />
      <TextArea
        aria-label={t("ui.design.areaLabel")}
        placeholder={t("ui.design.areaLabel")}
        error={t("ui.design.errorText")}
      />
      <div className="ds-row">
        <TileCard name={t("ui.design.tileName")} onClick={() => undefined}>
          <Bot size={20} aria-hidden="true" />
        </TileCard>
        <Tag>{t("ui.design.tag")}</Tag>
        <RowButton>{t("ui.design.rowButton")}</RowButton>
      </div>
      <div className="ds-row">
        <MemoryLinkCard id={1}>{t("ui.design.noteCard")}</MemoryLinkCard>
        <Button onClick={() => setNoteOpen(true)}>
          {t("ui.design.openNote")}
        </Button>
      </div>
      {noteOpen ? (
        <NoteEditDialog
          id={0}
          title={t("ui.design.noteCard")}
          onClose={() => setNoteOpen(false)}
        />
      ) : null}
      <NoteEditor
        rows={2}
        edit={{
          text: note,
          latest: t("ui.design.noteCard"),
          busy: false,
          type: setNote,
        }}
      />
      <Disclosure
        title={t("ui.design.disclosure")}
        mark={<Dot label={t("update.dot")} />}
      >
        {t("ui.design.disclosureBody")}
      </Disclosure>
      <EmptyState icon={Inbox} text={t("ui.design.emptyText")} />
      <Skeleton rows={2} />
      <DiffLines lines={["+ new line", "- old line", "  kept line"]} />
      <ChangeList
        changes={[
          {
            path: "SKILL.md",
            kind: "changed",
            lines: ["- old line", "+ new line"],
          },
        ]}
      />
      <FileText read={() => Promise.resolve({ text: "print(1)" })} />
      <ErrorNote text={t("ui.design.errorText")} retry={() => undefined} />
      <Note>{t("ui.design.noteText")}</Note>
      <div className="ds-row">
        <Dot label={t("update.dot")} />
        {t("update.dot")}
      </div>
      <div className="ds-row">
        <Button onClick={() => setOpen(true)}>
          {t("ui.design.openDialog")}
        </Button>
        <Button onClick={() => setCard(true)}>
          {t("ui.design.skillCard")}
        </Button>
        <Button onClick={() => setDrawer("normal")}>
          {t("ui.design.openDrawer")}
        </Button>
        <Button onClick={() => setDrawer("wide")}>
          {t("ui.design.openWide")}
        </Button>
      </div>
      {card ? (
        <SkillConfirm
          card={{
            id: 0,
            source: "upload",
            source_ref: "",
            name: t("ui.design.skillName"),
            description: t("ui.design.skillDescription"),
            files: [
              { path: "SKILL.md", size: 400, script: false },
              { path: "scripts/run.py", size: 2000, script: true },
            ],
            scripts: 1,
            update: null,
            bots: [],
          }}
          close={() => setCard(false)}
          installed={() => setCard(false)}
        />
      ) : null}
      {drawer ? (
        <Drawer
          title={t("ui.design.drawerTitle")}
          size={drawer === "wide" ? "wide" : undefined}
          onClose={() => setDrawer(null)}
        >
          <p className="sub">{t("ui.design.dialogBody")}</p>
        </Drawer>
      ) : null}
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
