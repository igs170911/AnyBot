import { gateZh } from "./gate-zh";
import { auth } from "./zh/auth";
import { avatar } from "./zh/avatar";
import { backup } from "./zh/backup";
import { bots } from "./zh/bots";
import { changes } from "./zh/changes";
import { chat } from "./zh/chat";
import { code } from "./zh/code";
import { err } from "./zh/err";
import { face } from "./zh/face";
import { flows } from "./zh/flows";
import { lib } from "./zh/lib";
import { machines } from "./zh/machines";
import { manage } from "./zh/manage";
import { mcp } from "./zh/mcp";
import { mcpApp } from "./zh/mcpApp";
import { memory } from "./zh/memory";
import { models } from "./zh/models";
import { notify } from "./zh/notify";
import { now } from "./zh/now";
import { outputs } from "./zh/outputs";
import { pages } from "./zh/pages";
import { palette } from "./zh/palette";
import { pwa } from "./zh/pwa";
import { schedule } from "./zh/schedule";
import { security } from "./zh/security";
import { setup } from "./zh/setup";
import { shell } from "./zh/shell";
import { skills } from "./zh/skills";
import { system } from "./zh/system";
import { tasks } from "./zh/tasks";
import { threads } from "./zh/threads";
import { ui } from "./zh/ui";
import { update } from "./zh/update";

/**
 * 繁體中文: the source of every string shown on screen. Keys are grouped by
 * area; `{name}` is a parameter. Other languages (en.ts) must have the same keys.
 */
export const zhTW = {
  chat,
  changes,
  shell,
  threads,
  palette,
  notify,
  code,
  now,
  outputs,
  pages,
  flows,
  pwa,
  setup,
  auth,
  manage,
  machines,
  mcp,
  mcpApp,
  memory,
  bots,
  avatar,
  face,
  schedule,
  security,
  skills,
  models,
  system,
  backup,
  update,
  tasks,
  ui,
  lib,
  err,
  common: {
    save: "儲存",
    cancel: "取消",
    confirm: "確定",
    retry: "重試",
    loading: "載入中",
    clear: "清除",
    more: "更多",
    filter: "篩選",
    close: "關閉",
    done: "完成",
    gotIt: "知道了",
    colon: "：",
    comma: "，",
    listSep: "、",
    dot: "・",
  },
  tips: {
    replyTitle: "滑過回答就有這些",
    replyBody: "按表情、回覆、更多（複製、重新產生…）。手機上長按。",
    interjectTitle: "Bot 回答時也能插話",
    interjectBody:
      "直接送出，它下一步就會看到。想等它做完再說，按送出旁的小箭頭；手機上長按送出。",
    step: "{n}／{total}",
  },
  facePresets: {
    name: "我的風格 {n}",
    railPreview: "左欄大小預覽",
  },
  gate: gateZh,
  stepResult: {
    waiting: "還沒有輸出",
    created: "新建 {path}",
    changed: "改了 {path}",
    added: "新增 {n} 行",
    removed: "刪掉 {n} 行",
    cut: "差異太長，後面省略了",
    prompt: "送給模型的提示詞",
    promptLoading: "讀取提示詞中…",
    promptGone: "這一步的提示詞已經不在了",
    expired: "內容已過期（保留 30 天）",
  },
  files: {
    workDir: "工作資料夾",
  },
};

/** The shape every language follows: same keys, every value a string. */
type Shape<T> = { [K in keyof T]: T[K] extends string ? string : Shape<T[K]> };
export type Messages = Shape<typeof zhTW>;
