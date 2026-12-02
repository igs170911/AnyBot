import { t } from "../i18n";
import { api, type Bot } from "../lib/api";
import { go } from "../lib/router";
import { reasonOf, saving, toast } from "./toastStore";

/** Ask for a file with the system's picker; null if none was chosen. */
function pickFile(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = () => resolve(input.files?.[0] ?? null);
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/** A file name with nothing a file system dislikes. */
export function fileNameOf(name: string): string {
  return `${name.replace(/[\\/:*?"<>|\s]+/g, "_")}.anybot`;
}

function save(file: string, content: string) {
  const url = URL.createObjectURL(
    new Blob([content], { type: "application/json" }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = file;
  a.click();
  URL.revokeObjectURL(url);
}

/** Copy, export and import of Bots; `changed` makes the lists look again. */
export function botPack(changed: () => void) {
  return {
    copy: async (bot: Pick<Bot, "id">) => {
      const made = await saving(() => api.copyBot(bot.id));
      if (!made) return;
      toast.saved(t("ui.pack.copied", { name: made.name }));
      changed();
    },
    exportFile: async (bot: Pick<Bot, "id" | "name">) => {
      try {
        const pack = await api.exportBot(bot.id);
        const file = fileNameOf(bot.name);
        save(file, JSON.stringify(pack, null, 2));
        toast.saved(t("ui.pack.exported", { file }));
      } catch (err) {
        toast.failed(reasonOf(err));
      }
    },
    /** Pick a file, make the Bot from it and open its settings to be looked over. */
    importFile: async () => {
      const file = await pickFile(".anybot,application/json");
      if (!file) return;
      let pack: unknown;
      try {
        pack = JSON.parse(await file.text());
      } catch {
        toast.failed(t("ui.pack.notBotFile"));
        return;
      }
      try {
        const made = await api.importBot(pack);
        toast.saved(t("ui.pack.imported", { name: made.name }));
        changed();
        go(`#/manage/bot/${made.id}`);
      } catch (err) {
        toast.failed(reasonOf(err));
      }
    },
  };
}
