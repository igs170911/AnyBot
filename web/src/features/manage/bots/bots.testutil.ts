import type { Bot, BotDetail } from "../../../lib/api";

export const FACE = { shape: "squircle", accessory: null, color: "#ffcc00" };

export const ANN: Bot = {
  id: 1,
  name: "Ann",
  description: "",
  instructions: "be nice",
  face: FACE,
  pinned: false,
  sort: 0,
  group_id: null,
  deleted: false,
  kind: "bot",
  members: [],
};
export const BEN: Bot = { ...ANN, id: 2, name: "Ben", instructions: "" };

export const detail = (b: Bot, extra: Partial<BotDetail> = {}): BotDetail => ({
  ...b,
  models: { main: null, fallbacks: [] },
  threads: 3,
  ...extra,
});

const set = (value: unknown, source = "default") => ({ value, source });

/** What `/settings?bot=` answers. */
export const SETTINGS = {
  settings: {
    "bot.tools.files": set(true),
    "bot.tools.browser": set(false),
    "bot.tools.screen": set(false),
    "bot.permission_mode": set("rules", "bot"),
    "bot.max_steps": set(50, "bot"),
    "bot.max_threads": set(3),
    "bot.stuck_action": set("ask"),
    "bot.work_dir": set(""),
    "bot.summary_model": set(""),
    "bot.memory_curate": set(true),
    "bot.post_check": set(false),
  },
};

/** The calls a Bot page makes besides the Bot itself. */
export const PAGE_ROUTES = {
  "GET /settings": SETTINGS,
  "GET /gate/rules": { rules: [] },
  "GET /providers": { providers: [] },
  "GET /history/bot/:id": { changes: [] },
};
