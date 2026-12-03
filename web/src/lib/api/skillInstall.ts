import { request } from "../request";
import type { FileChange, SkillBot, SkillFileInfo } from "./skills";

/** The confirm card of a skill that is waiting to be installed. */
export type InstallCard = {
  id: number;
  source: string;
  source_ref: string;
  name: string;
  description: string;
  files: SkillFileInfo[];
  scripts: number;
  /** Set when it would replace a skill with the same name. */
  update: {
    skill_id: number;
    from: number;
    to: number;
    changes: FileChange[];
  } | null;
  /** The Bots that would know it once installed. */
  bots: SkillBot[];
};

/** One line of the market: `new`, `added` or `update`. */
export type MarketEntry = {
  key: string;
  name: string;
  description: string;
  kind: "builtin" | "github";
  reference: string;
  state: "new" | "added" | "update";
  skill_id: number | null;
};

function base64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000)
    bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

export const skillInstallApi = {
  /** A zip the user picked. */
  stageSkillZip: (file: File) =>
    request<InstallCard>("POST", "/skills/pending/zip", file),
  /** A folder the user picked: every file with its path, as JSON and base64. */
  stageSkillFolder: async (files: File[]) => {
    const list = await Promise.all(
      files.map(async (f) => ({
        path: f.webkitRelativePath || f.name,
        data: base64(new Uint8Array(await f.arrayBuffer())),
      })),
    );
    return request<InstallCard>("POST", "/skills/pending/folder", {
      files: list,
    });
  },
  /** A GitHub folder address, `owner/repo/path`, or the address of a SKILL.md. */
  stageSkillRemote: (source: string) =>
    request<InstallCard>("POST", "/skills/pending/github", { source }),
  stageSkillMarket: (key: string) =>
    request<InstallCard>("POST", "/skills/pending/market", { key }),
  pendingSkillFile: (id: number, path: string) =>
    request<{ path: string; text: string | null }>(
      "GET",
      `/skills/pending/${id}/file?path=${encodeURIComponent(path)}`,
    ),
  /** The card of a waiting skill. */
  pendingSkill: (id: number) =>
    request<InstallCard>("GET", `/skills/pending/${id}`),
  /** Change SKILL.md on the card: the card is made again, with a new id. */
  editPendingSkillMd: (id: number, text: string) =>
    request<InstallCard>("PUT", `/skills/pending/${id}/md`, { text }),
  installSkill: (id: number) =>
    request<{ id: number; name: string; version: number; updated: boolean }>(
      "POST",
      `/skills/pending/${id}/install`,
      {},
    ),
  cancelSkill: (id: number) =>
    request<{ id: number }>("DELETE", `/skills/pending/${id}`),
  skillMarket: () =>
    request<{ skills: MarketEntry[] }>("GET", "/skills/market").then(
      (r) => r.skills,
    ),
  refreshSkillMarket: () =>
    request<{ skills: MarketEntry[] }>(
      "POST",
      "/skills/market/refresh",
      {},
    ).then((r) => r.skills),
};
