import { Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import { ApiError } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import {
  memoryApi,
  type NoteDetail,
  type NoteVersion,
} from "../../lib/memoryApi";
import { go } from "../../lib/router";
import { Button } from "../../ui/Button";
import { DiffLines } from "../../ui/DiffLines";
import { Disclosure } from "../../ui/Disclosure";
import { ErrorNote } from "../../ui/ErrorNote";
import { FieldRow } from "../../ui/FieldRow";
import { ListRow } from "../../ui/ListRow";
import { Markdown } from "../../ui/markdown/Markdown";
import { useNoteDelete } from "../../ui/noteDelete";
import { Page } from "../../ui/Page";
import { RowActions } from "../../ui/RowActions";
import { Section } from "../../ui/Section";
import { Select } from "../../ui/Select";
import { Skeleton } from "../../ui/Skeleton";
import { Tag } from "../../ui/Tag";
import { TextArea } from "../../ui/TextArea";
import { Toggle } from "../../ui/Toggle";
import { saving } from "../../ui/toastStore";
import "./memory.css";

const KINDS = ["person", "project", "topic", "journal"] as const;

function authorText(v: NoteVersion): string {
  const key = `memory.note.author.${v.author === "user" || v.author === "bot" ? v.author : "curate"}`;
  return t(key as "memory.note.author.user");
}

/** The versions of a note, newest first; each opens to what it changed (FR-mem-32). */
function Versions({ versions, now }: { versions: NoteVersion[]; now: number }) {
  return (
    <Section title={t("memory.note.versions")}>
      {versions.map((v, i) => (
        <Disclosure
          key={v.id}
          defaultOpen={i === 0}
          title={`${t("memory.note.version", { n: versions.length - i })} · ${authorText(v)} · ${whenText(v.created_ms, now)}`}
        >
          {v.diff.some((l) => l.op !== "=") ? (
            <DiffLines
              lines={v.diff.map(
                (l) => `${l.op === "=" ? " " : l.op} ${l.text}`,
              )}
            />
          ) : (
            <p className="sub">{t("memory.note.noChange")}</p>
          )}
        </Disclosure>
      ))}
    </Section>
  );
}

/** The text of a note chunk by chunk, each with where it came from. */
function Chunks({ d }: { d: NoteDetail }) {
  return (
    <>
      {d.chunks.map((c) => (
        <div key={c.id} className="mem-chunk">
          {c.heading && c.heading !== d.note.title ? <b>{c.heading}</b> : null}
          {c.stale ? <Tag>{t("memory.note.stale")}</Tag> : null}
          <Markdown text={c.body} />
          {c.sources.map((s) => (
            <a
              key={`${s.thread_id}-${s.seq}`}
              className="sub mem-source"
              href={`#/chat/${s.bot_id}/${s.thread_id}/${s.seq}`}
            >
              {t("memory.note.source")} #{s.seq}
            </a>
          ))}
        </div>
      ))}
    </>
  );
}

/** One note: its text (editable), settings, links, backlinks and versions with their differences. */
export function NotePage({ id }: { id: number }) {
  const t = useT();
  const [d, setD] = useState<NoteDetail | null>(null);
  const [problem, setProblem] = useState<"gone" | "failed" | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const load = useCallback(() => {
    memoryApi.note(id).then(
      (n) => {
        setD(n);
        setProblem(null);
      },
      (e: unknown) =>
        setProblem(
          e instanceof ApiError && e.status === 404 ? "gone" : "failed",
        ),
    );
  }, [id]);
  useEffect(load, [load]);
  const again = useRef(load);
  again.current = load;
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "memory.changed") again.current();
      }),
    [],
  );
  const del = useNoteDelete({
    changed: () => (d?.note.deleted_ms === null ? go("#/memory") : load()),
  });
  const now = Date.now();
  const back = { label: t("memory.note.back"), href: "#/memory" };
  const trouble =
    problem === "gone" ? (
      <ErrorNote text={t("memory.note.gone")} />
    ) : problem ? (
      <ErrorNote text={t("memory.note.loadFailed")} retry={load} />
    ) : null;
  // words being typed stay on screen whatever happens to the note
  if (trouble && (!d || (problem === "gone" && editing === null)))
    return (
      <Page kind="settings" back={back}>
        {trouble}
      </Page>
    );
  if (!d)
    return (
      <Page kind="settings" back={back}>
        <Skeleton rows={4} />
      </Page>
    );
  const note = d.note;
  const patch = (p: { kind?: string; pinned?: boolean }) =>
    void saving(() => memoryApi.update(id, p)).then(load);
  const save = async () => {
    if (editing === null) return;
    if (await saving(() => memoryApi.update(id, { body: editing }))) {
      setEditing(null);
      load();
    }
  };
  return (
    <Page
      kind="settings"
      title={note.title}
      back={back}
      actions={
        <RowActions
          items={[
            {
              icon: Trash2,
              label: t("memory.delete"),
              danger: true,
              onSelect: () => del.ask({ id, title: note.title }),
            },
          ]}
        />
      }
    >
      {trouble}
      <Section
        title={t("memory.note.body")}
        action={
          editing === null ? (
            <Button size="sm" onClick={() => setEditing(note.body)}>
              {t("memory.edit")}
            </Button>
          ) : undefined
        }
      >
        {editing === null ? (
          <Chunks d={d} />
        ) : (
          <>
            <TextArea
              aria-label={t("memory.note.body")}
              rows={10}
              value={editing}
              onChange={(e) => setEditing(e.target.value)}
            />
            <div className="mem-actions">
              <Button onClick={() => setEditing(null)}>
                {t("memory.note.cancel")}
              </Button>
              <Button variant="primary" onClick={() => void save()}>
                {t("memory.save")}
              </Button>
            </div>
          </>
        )}
      </Section>
      <Section title={t("memory.note.settings")}>
        <FieldRow label={t("memory.note.kind")}>
          <Select
            label={t("memory.note.kind")}
            value={note.kind}
            onChange={(kind) => patch({ kind })}
            options={KINDS.map((k) => ({
              value: k,
              label: t(`memory.kind.${k}`),
            }))}
          />
        </FieldRow>
        <FieldRow label={t("memory.note.scope")}>
          <Tag>{t(`memory.scope.${note.scope}`)}</Tag>
        </FieldRow>
        <FieldRow label={t("memory.note.pinned")}>
          <Toggle
            label={t("memory.note.pinned")}
            on={note.pinned}
            onChange={(pinned) => patch({ pinned })}
          />
        </FieldRow>
      </Section>
      <Section title={t("memory.note.links")}>
        {d.links.length === 0 && d.backlinks.length === 0 ? (
          <p className="sub">{t("memory.note.noLinks")}</p>
        ) : null}
        {d.links.map((l) => (
          <ListRow
            key={l.title}
            title={l.title}
            href={l.target === null ? undefined : `#/memory/${l.target}`}
          />
        ))}
        {d.backlinks.map((l) => (
          <ListRow
            key={`b${l.id}`}
            title={l.title}
            meta={[t("memory.note.backlinks")]}
            href={`#/memory/${l.id}`}
          />
        ))}
      </Section>
      {d.similar && d.similar.length > 0 ? (
        <Section title={t("memory.note.similar")}>
          {d.similar.map((n) => (
            <ListRow
              key={n.id}
              title={n.title}
              meta={[t(`memory.kind.${n.kind}`), n.score.toFixed(2)]}
              href={`#/memory/${n.id}`}
            />
          ))}
        </Section>
      ) : null}
      <Versions versions={d.versions} now={now} />
      {del.dialog}
    </Page>
  );
}
