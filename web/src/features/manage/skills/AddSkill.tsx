import { Puzzle, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { hasKey, t, useT } from "../../../i18n";
import { api, type InstallCard, type MarketEntry } from "../../../lib/api";
import { go } from "../../../lib/router";
import { Button } from "../../../ui/Button";
import { ErrorNote } from "../../../ui/ErrorNote";
import { IconButton } from "../../../ui/IconButton";
import { ListRow } from "../../../ui/ListRow";
import { Page } from "../../../ui/Page";
import { Section } from "../../../ui/Section";
import { SkillConfirm } from "../../../ui/SkillConfirm";
import { Tag } from "../../../ui/Tag";
import { TextField } from "../../../ui/TextField";
import { reasonOf, toast } from "../../../ui/toastStore";

/** The market keeps English; its own entries are said in the page's language. */
function aboutOf(e: MarketEntry): string {
  const key = `skills.market.${e.key}`;
  return hasKey(key) ? t(key) : e.description;
}

function MarketRows({
  entries,
  ask,
}: {
  entries: MarketEntry[];
  ask: (key: string) => void;
}) {
  const tr = useT();
  return entries.map((e) => (
    <ListRow
      key={e.key}
      icon={Puzzle}
      title={e.name}
      meta={[aboutOf(e)]}
      status={
        e.state === "added" ? <Tag>{tr("skills.add.joined")}</Tag> : undefined
      }
      actions={
        e.state === "added" ? undefined : (
          <Button size="sm" onClick={() => ask(e.key)}>
            {e.state === "update"
              ? tr("skills.add.update")
              : tr("skills.add.join")}
          </Button>
        )
      }
    />
  ));
}

/** `#/manage/skills/add`: upload, GitHub or an address, the market — every one ends in the confirm card. */
export function AddSkill() {
  const tr = useT();
  const zip = useRef<HTMLInputElement>(null);
  const folder = useRef<HTMLInputElement>(null);
  const [source, setSource] = useState("");
  const [card, setCard] = useState<InstallCard | null>(null);
  const [market, setMarket] = useState<MarketEntry[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const loadMarket = useCallback(async () => {
    try {
      setMarket(await api.skillMarket());
      setError("");
    } catch (e) {
      setError(reasonOf(e));
    }
  }, []);
  useEffect(() => {
    void loadMarket();
  }, [loadMarket]);

  const stage = async (run: () => Promise<InstallCard>) => {
    setBusy(true);
    try {
      setCard(await run());
    } catch (e) {
      toast.failed(reasonOf(e));
    } finally {
      setBusy(false);
    }
  };
  const refresh = async () => {
    try {
      setMarket(await api.refreshSkillMarket());
      toast.saved(tr("skills.add.refreshed"));
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };
  const builtin = (market ?? []).filter((e) => e.kind === "builtin");
  const anthropic = (market ?? []).filter((e) => e.kind === "github");
  const askMarket = (key: string) =>
    void stage(() => api.stageSkillMarket(key));

  return (
    <Page
      kind="settings"
      title={tr("skills.add.title")}
      back={{ label: tr("skills.add.back"), href: "#/manage/skills" }}
    >
      <Section title={tr("skills.add.upload")}>
        <div className="sk-add">
          <Button disabled={busy} onClick={() => zip.current?.click()}>
            {tr("skills.add.zip")}
          </Button>
          <Button disabled={busy} onClick={() => folder.current?.click()}>
            {tr("skills.add.folder")}
          </Button>
        </div>
        <input
          ref={zip}
          type="file"
          accept=".zip,application/zip"
          hidden
          aria-label={tr("skills.add.zip")}
          onChange={(e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (f) void stage(() => api.stageSkillZip(f));
          }}
        />
        <input
          ref={folder}
          type="file"
          // a folder: the browser gives every file inside with its path
          {...{ webkitdirectory: "" }}
          hidden
          aria-label={tr("skills.add.folder")}
          onChange={(e) => {
            const files = [...(e.target.files ?? [])];
            e.target.value = "";
            if (files.length > 0) void stage(() => api.stageSkillFolder(files));
            else toast.failed(tr("skills.add.noneSelected"));
          }}
        />
      </Section>
      <Section title={tr("skills.add.remote")}>
        <form
          className="sk-add"
          onSubmit={(e) => {
            e.preventDefault();
            if (source.trim())
              void stage(() => api.stageSkillRemote(source.trim()));
          }}
        >
          <TextField
            aria-label={tr("skills.add.remoteLabel")}
            placeholder={tr("skills.add.remotePlaceholder")}
            value={source}
            onChange={(e) => setSource(e.target.value)}
          />
          <Button type="submit" disabled={busy || !source.trim()}>
            {busy ? tr("skills.add.checking") : tr("skills.add.install")}
          </Button>
        </form>
      </Section>
      {error ? (
        <ErrorNote
          text={t("skills.add.marketFailed")}
          retry={() => void loadMarket()}
        />
      ) : null}
      {builtin.length > 0 ? (
        <Section
          title={tr("skills.add.builtin")}
          action={
            <IconButton
              icon={RefreshCw}
              label={tr("skills.add.refresh")}
              onClick={() => void refresh()}
            />
          }
        >
          <MarketRows entries={builtin} ask={askMarket} />
        </Section>
      ) : null}
      {anthropic.length > 0 ? (
        <Section title={tr("skills.add.anthropic")}>
          <MarketRows entries={anthropic} ask={askMarket} />
        </Section>
      ) : null}
      {card ? (
        <SkillConfirm
          card={card}
          close={() => setCard(null)}
          installed={(done) => go(`#/manage/skills/${done.id}`)}
        />
      ) : null}
    </Page>
  );
}
