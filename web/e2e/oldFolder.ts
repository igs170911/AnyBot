import { createCipheriv, randomBytes } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";

/** The old version's key as `vault.key` holds it (64 hex digits). */
export const OLD_KEY =
  "6b6579206f6620746865206f6c642076657273696f6e20666f72207465737473";

/** Seal like the old version: `enc:v1:` + hex(nonce ‖ AES-256-GCM ciphertext ‖ tag), AAD `anybot-state-v1`. */
function sealed(plain: string): string {
  const nonce = randomBytes(12);
  const c = createCipheriv("aes-256-gcm", Buffer.from(OLD_KEY, "hex"), nonce);
  c.setAAD(Buffer.from("anybot-state-v1"));
  const body = Buffer.concat([
    c.update(plain, "utf8"),
    c.final(),
    c.getAuthTag(),
  ]);
  return `enc:v1:${Buffer.concat([nonce, body]).toString("hex")}`;
}

function put(file: string, data: unknown) {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, typeof data === "string" ? data : JSON.stringify(data));
}

const T0 = 1_762_300_000_000;

/**
 * An old-format AnyBot folder shaped like the person's (wiki 22 「要搬什麼」):
 * 3 Bots, 3 keys, a few conversations, 3 skills of their own, pages, 4 MCP
 * connectors, 2 memories, a browser profile and a docs cache that stay behind.
 */
export function writeOldFolder(dir: string) {
  const msgs = [];
  for (let i = 0; i < 6; i++) {
    const at = T0 + i * 60_000;
    msgs.push({ role: "User", text: `幫我查第 ${i + 1} 個網站的價格`, at });
    msgs.push({
      role: "Assistant",
      text: `第 ${i + 1} 個網站的價格是 **${100 + i} 元**。`,
      at: at + 1000,
      tool_calls: [
        {
          id: "c",
          name: "browser",
          args: JSON.stringify({
            action: "open",
            url: `https://shop.example/${i}`,
          }),
        },
      ],
    });
    msgs.push({ role: "Tool", text: "page", tool_call_id: "c", at: at + 2000 });
  }
  put(path.join(dir, "chats/bot-8.json"), { messages: msgs });
  put(path.join(dir, "chats/threads/bot-8.json"), [
    [
      "整理下週行程",
      [
        { role: "User", text: "整理下週行程", at: T0 - 86_400_000 },
        {
          role: "Assistant",
          text: "好的，下週一開會、週三出差。",
          at: T0 - 86_390_000,
        },
      ],
    ],
  ]);
  put(path.join(dir, "chats/bot-2.json"), {
    messages: [
      { role: "User", text: "你好", at: T0 },
      { role: "Assistant", text: "你好！", at: T0 + 1000 },
    ],
  });
  for (const name of ["notes-helper", "daily-brief"]) {
    put(
      path.join(dir, "skills", name, "SKILL.md"),
      `---\nname: ${name}\ndescription: ${name} from the old version\n---\nDo ${name}.\n`,
    );
  }
  const builtin = [
    "pdf",
    "xlsx",
    "docx",
    "pptx",
    "web-design",
    "deep-research",
    "browser-automation",
    "skill-creator",
  ];
  const page = (id: number, bot: number) => ({
    id,
    bot,
    title: `報告 ${id}`,
    body: `# 報告 ${id}\n\n內容`,
    created: T0 + 10,
    updated: T0 + 20,
    revision: 1,
  });
  put(path.join(dir, "state.json"), {
    bots: [
      {
        id: 8,
        name: "Master",
        description: "主力助理",
        soul: "冷靜、簡短。",
        instructions: "幫我處理日常的事。",
        shape: "star",
        color: "#c96442",
        provider: "Custom",
        model: "qwen3.8-flash-next",
        fallbacks: [{ provider: "Xai", model: "grok-4" }],
        thinking: "high",
        tools_enabled: true,
        allow_rules: ["shell:ls *"],
        memories: ["喜歡簡短的回答"],
      },
      {
        id: 2,
        name: "Bot",
        shape: "blob",
        color: "#4a7bd0",
        provider: "OpenCodeGo",
        model: "kimi-k3",
        memories: ["住在台北"],
      },
      {
        id: 4,
        name: "本機模型",
        shape: "egg",
        color: "#5a9a6a",
        provider: "Ollama",
        model: "llama3.2",
      },
    ],
    providers: {
      custom: {
        api_key: sealed("sk-e2e-custom"),
        base_url: "http://127.0.0.1:9/v1",
      },
      "opencode-go": { api_key: sealed("sk-e2e-ocg") },
      xai: { api_key: sealed("xai-e2e") },
      ollama: { base_url: "http://127.0.0.1:9/v1" },
    },
    skills: [
      ...builtin.map((n) => ({
        name: n,
        description: "",
        instructions: "",
        source: `builtin:${n}`,
      })),
      { name: "notes-helper", description: "notes", instructions: "" },
      {
        name: "trip-planner",
        description: "plans trips",
        instructions: "Plan the trip.",
      },
      { name: "daily-brief", description: "brief", instructions: "" },
    ],
    pages: [page(1, 1), page(2, 1), page(3, 6), page(4, 6), page(5, 8)],
    mcp_servers: [
      {
        name: "fetch",
        command: "uvx",
        args: ["mcp-server-fetch"],
        enabled: true,
        env: { API_KEY: sealed("mcp-e2e") },
      },
      { name: "thinking", command: "npx", args: ["thinking"], enabled: true },
      {
        name: "playwright",
        command: "npx",
        args: ["@playwright/mcp"],
        enabled: true,
      },
      {
        name: "time",
        command: "uvx",
        args: ["mcp-server-time"],
        enabled: true,
      },
    ],
    direct_mode: true,
    smart_mode: true,
  });
  writeFileSync(path.join(dir, "vault.key"), OLD_KEY);
  put(path.join(dir, "browser/Default/Cookies"), "x".repeat(4096));
  put(path.join(dir, "docs.db"), "x".repeat(8192));
}
