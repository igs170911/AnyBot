import { CornerLeftUp, Folder } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import { api, type Bot } from "../../lib/api";
import {
  type FolderLook,
  isAddress,
  projectsApi,
} from "../../lib/api/projects";
import { type CapabilityLevel, gateApi } from "../../lib/gateApi";
import { go } from "../../lib/router";
import { Checkbox } from "../../ui/Checkbox";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { RowButton } from "../../ui/RowButton";
import { Select } from "../../ui/Select";
import { TextField } from "../../ui/TextField";
import { reasonOf } from "../../ui/toastStore";
import { Working } from "../../ui/Working";

/** Wait for the typing to pause before looking at the folder. */
const TYPING_MS = 250;
/** The picture with its margin is 24px wide. */
const FACE = 24 / 28;

/** The folder the words in the box name: looked up as they are typed. */
function useFolder(path: string) {
  const [look, setLook] = useState<FolderLook | null>(null);
  const [problem, setProblem] = useState("");
  const latest = useRef(0);
  useEffect(() => {
    const mine = ++latest.current;
    const ask = () =>
      projectsApi
        .folders(path)
        .then((l) => {
          if (mine !== latest.current) return;
          setLook(l);
          setProblem("");
        })
        .catch((e) => mine === latest.current && setProblem(reasonOf(e)));
    // what was found is about the folder named before
    setLook(null);
    if (isAddress(path)) return setProblem("");
    const timer = window.setTimeout(ask, path ? TYPING_MS : 0);
    return () => window.clearTimeout(timer);
  }, [path]);
  return { look, problem };
}

/** How far the Bot may go with files; null until it is known. */
function useFileLevel(bot: number): CapabilityLevel | null {
  const [level, setLevel] = useState<CapabilityLevel | null>(null);
  useEffect(() => {
    let here = true;
    setLevel(null);
    gateApi
      .capabilities(bot)
      .then((r) => {
        const files = r.capabilities.find((c) => c.id === "files");
        if (here) setLevel(files?.level ?? null);
      })
      .catch(() => {});
    return () => {
      here = false;
    };
  }, [bot]);
  return level;
}

/** 「開專案」: a folder of the computer AnyBot runs on and who works in it; then their first conversation there opens. */
export function OpenProject({
  bots,
  last,
  close,
}: {
  bots: Bot[];
  /** The Bot that worked in a project last. */
  last?: number;
  close: () => void;
}) {
  const t = useT();
  const [path, setPath] = useState("");
  const [picked, setPicked] = useState(last);
  const [allow, setAllow] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const { look, problem } = useFolder(path);
  const bot = bots.find((b) => b.id === picked) ?? bots[0];
  const level = useFileLevel(bot.id);
  const address = isAddress(path);
  const asks = level !== null && level !== "develop";
  const choose = (p: string) => {
    setError("");
    setPath(p);
  };
  const start = async () => {
    setBusy(true);
    try {
      const dir = address ? await projectsApi.clone(path) : look?.path;
      const made = await api.createThread(bot.id, dir);
      if (asks && allow)
        await gateApi.setCapability(bot.id, "files", "develop");
      go(`#/chat/${bot.id}/${made.id}`);
    } catch (e) {
      setError(reasonOf(e));
      setBusy(false);
    }
  };
  const sep = look?.path.includes("\\") ? "\\" : "/";
  const inside = (name: string) =>
    look?.path.endsWith(sep) ? look.path + name : `${look?.path}${sep}${name}`;
  return (
    <Dialog
      title={t("code.dialog")}
      onClose={close}
      confirm={{
        label: t(address ? "code.get" : "code.start"),
        onClick: () => void start(),
        disabled: busy || !(address || look?.ready) || level === null,
      }}
    >
      <FieldRow stacked label={t("code.folder")}>
        <TextField
          aria-label={t("code.folder")}
          value={path}
          placeholder={t("code.folderHint")}
          autoCapitalize="off"
          spellCheck={false}
          error={error || problem || undefined}
          onChange={(e) => choose(e.target.value)}
        />
      </FieldRow>
      {address ? (
        <p className="code-none">{t("code.getHint")}</p>
      ) : (
        <ul className="code-folders" aria-label={t("code.inside")}>
          {look?.up ? (
            <li>
              <RowButton onClick={() => choose(look.up ?? "")}>
                <CornerLeftUp size={16} aria-hidden="true" />
                {t("code.up")}
              </RowButton>
            </li>
          ) : null}
          {look?.folders.map((name) => (
            <li key={name}>
              <RowButton onClick={() => choose(inside(name))}>
                <Folder size={16} aria-hidden="true" />
                {name}
              </RowButton>
            </li>
          ))}
          {look?.folders.length === 0 ? (
            <li className="code-none">{t("code.noInside")}</li>
          ) : null}
        </ul>
      )}
      {busy && address ? <Working label={t("code.getting")} /> : null}
      <FieldRow stacked label={t("code.who")}>
        <Select
          label={t("code.who")}
          value={String(bot.id)}
          options={bots.map((b) => ({
            value: String(b.id),
            label: b.name,
            lead: <ChatFace bot={b} bots={bots} scale={FACE} />,
          }))}
          onChange={(v) => setPicked(Number(v))}
          search={bots.length > 8}
        />
      </FieldRow>
      {asks ? (
        <div className="code-allow">
          <Checkbox
            label={t("code.level", { name: bot.name })}
            checked={allow}
            onChange={setAllow}
          />
          <span>
            {t("code.level", { name: bot.name })}
            <small>{t("code.levelHint", { name: bot.name })}</small>
          </span>
        </div>
      ) : null}
    </Dialog>
  );
}
