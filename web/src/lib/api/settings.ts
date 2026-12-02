import { request } from "../request";

export type SettingValue = { value: unknown; source: string };
/** A Bot setting as one Bot (or the shared default) sees it. */
export type BotSettings = Record<string, SettingValue>;

export const settingsApi = {
  getSetting: (key: string) =>
    request<SettingValue>("GET", `/settings/${encodeURIComponent(key)}`),
  putSetting: (key: string, value: unknown) =>
    request<SettingValue>("PUT", `/settings/${encodeURIComponent(key)}`, {
      value,
    }),
  /** `who` is a Bot id, or `default` for the settings shared by all Bots. */
  botSettings: (who: string) =>
    request<{ settings: BotSettings }>("GET", `/settings?bot=${who}`).then(
      (r) => r.settings,
    ),
  putBotSetting: (who: string, key: string, value: unknown) =>
    request<SettingValue>(
      "PUT",
      `/settings/${encodeURIComponent(key)}?bot=${who}`,
      { value },
    ),
  resetBotSetting: (who: string, key: string) =>
    request<SettingValue>(
      "DELETE",
      `/settings/${encodeURIComponent(key)}?bot=${who}`,
    ),
};
