import { backupsApi } from "./api/backups";
import { botsApi } from "./api/bots";
import { historyApi } from "./api/history";
import { importsApi } from "./api/imports";
import { mcpApi } from "./api/mcp";
import { providersApi } from "./api/providers";
import { settingsApi } from "./api/settings";
import { skillInstallApi } from "./api/skillInstall";
import { skillLibraryApi, skillsApi } from "./api/skills";
import { systemApi } from "./api/system";
import { threadsApi } from "./api/threads";
import { updateApi } from "./api/update";
import { ApiError } from "./request";

export type { Backup, BackupRun, Backups } from "./api/backups";
export { backupUrl, UPLOADED } from "./api/backups";
export type {
  Bot,
  BotDetail,
  BotModelRef,
  BotModels,
  BotPatch,
  BotTemplate,
  Face,
  Group,
} from "./api/bots";
export type { Change } from "./api/history";
export type {
  ImportBatch,
  ImportLeft,
  ImportOverview,
  ImportPreview,
  ImportProgress,
  ImportReport,
} from "./api/imports";
export type {
  McpInput,
  McpServer,
  McpStatus,
  McpTool,
  McpValue,
} from "./api/mcp";
export type { ModelEvent } from "./api/modelStream";
export type {
  AgentInput,
  AgentLevel,
  AgentTemplate,
  AgentTest,
  Locality,
  Plan,
  PlanRow,
  Provider,
  ProviderInput,
  ProviderTemplate,
  TestResult,
  Usage,
  WeekUse,
} from "./api/providers";
export { tryAsk } from "./api/providers";
export type { BotSettings, SettingValue } from "./api/settings";
export type { InstallCard, MarketEntry } from "./api/skillInstall";
export type {
  FileChange,
  MadeRules,
  SkillDetail,
  SkillInfo,
  SlashSkill,
} from "./api/skills";
export type {
  AuthState,
  HttpsStatus,
  JobRow,
  NeedState,
  NeedsInstall,
  NeedsReport,
  Runtime,
  SandboxStatus,
  ServerEvent,
  Storage,
  TimeZones,
} from "./api/system";
export type { SearchHit, StepPrompt } from "./api/threads";
export type {
  UpdateCheck,
  UpdateResult,
  UpdateStatus,
} from "./api/update";
export type {
  AttachmentInfo,
  BotItem,
  ChatItem,
  ChatThread,
  MemoryUse,
  MessagesPage,
  QueuedMessage,
  ThreadPage,
  ThreadState,
  TurnStatus,
} from "./chatTypes";
export { ApiError };

export const api = {
  ...systemApi,
  ...backupsApi,
  ...importsApi,
  ...settingsApi,
  ...botsApi,
  ...historyApi,
  ...providersApi,
  ...threadsApi,
  ...skillsApi,
  ...skillLibraryApi,
  ...skillInstallApi,
  mcp: mcpApi,
  ...updateApi,
};
