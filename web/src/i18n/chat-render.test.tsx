import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { FaceGallery } from "../avatar/FaceGallery";
import { ApprovalCard } from "../features/chat/ApprovalCard";
import { ErrorCard } from "../features/chat/ErrorCard";
import { LimitCard, ResumeCard, StuckCard } from "../features/chat/LoopCards";
import { Messages } from "../features/chat/Messages";
import { ReplyBar } from "../features/chat/ReplyQuote";
import { SelectPanel } from "../features/chat/SelectPanel";
import { Steps } from "../features/chat/Steps";
import { stepsOnly } from "../features/chat/turnParts";
import { FaceEditor } from "../features/manage/bots/face/FaceEditor";
import { DeleteSecretDialog } from "../features/manage/security/DeleteSecretDialog";
import { SecretDialog } from "../features/manage/security/SecretDialog";
import type { ApprovalCardData, BotItem, ChatItem } from "../lib/chatTypes";
import { setLang } from "./index";

const CJK = /[㐀-鿿]/;

afterEach(() => {
  cleanup();
  setLang("zh-TW");
});

const at = new Date(2026, 11, 2, 9, 50).getTime();

const answer = (over: Partial<BotItem> = {}): BotItem => ({
  kind: "bot",
  turn_id: 1,
  seq: 2,
  end_seq: 2,
  at_ms: at,
  text: "Here is the answer.",
  status: "done",
  interrupted: false,
  model: "model-x",
  duration_ms: 1500,
  input: 10,
  output: 20,
  error: null,
  notes: [],
  resume: [],
  speaker: null,
  nth: null,
  total: null,
  versions: [],
  reactions: [],
  steps: [
    {
      id: "c1",
      name: "shell",
      args: { command: "ls" },
      state: "done",
      result: "ok",
      duration_ms: 10,
      seq: 1,
    },
  ],
  ...over,
});

const user: ChatItem = {
  kind: "user",
  seq: 1,
  at_ms: at,
  text: "Hi",
  attachments: [],
  memory: [],
};

const approval: ApprovalCardData = {
  kind: "approve",
  id: "a1",
  thread_id: 1,
  tool: "shell",
  machine: "this",
  mode: "ask",
  why: "no rule matches",
  unreadable: null,
  rule: null,
  shown: "make test",
  actions: [
    { category: "shell", action: "run", target: "make test", outcome: "ask" },
  ],
  drafts: [
    { category: "shell", action: "run", target: "make test", machine: "this" },
  ],
  deadline_ms: at + 60_000,
};

const noCjk = (text: string | null) => expect(text ?? "").not.toMatch(CJK);

describe("the chat in english", () => {
  it("messages_steps_and_stamps_have_no_chinese", () => {
    setLang("en");
    const { container } = render(
      <Messages
        items={[user, answer({ status: "interrupted", interrupted: true })]}
        pending={[]}
        onRetry={() => {}}
      />,
    );
    expect(container.textContent).toContain("Here is the answer.");
    noCjk(container.textContent);
  });

  it("the_steps_list_names_every_state_in_english", () => {
    setLang("en");
    const states = [
      "waiting",
      "running",
      "done",
      "failed",
      "denied",
      "stopped",
      "unknown",
    ] as const;
    const { container } = render(
      <Steps
        parts={stepsOnly(
          states.map((s, i) => ({
            id: String(i),
            name: "shell",
            args: { a: 1, b: 2 },
            state: s,
            result: null,
            duration_ms: null,
            seq: i,
          })),
        )}
      />,
    );
    expect(container.textContent).toContain("Denied");
    noCjk(container.textContent);
  });

  it("every_error_card_reads_in_english", () => {
    setLang("en");
    const kinds = [
      "quota_exceeded",
      "temporary",
      "auth_invalid",
      "unreachable",
      "context_too_long",
      "unsupported",
      "interrupted",
      "no_model",
      null,
    ];
    for (const kind of kinds) {
      const { container, unmount } = render(
        <ErrorCard item={answer({ error: { kind, message: "" } })} />,
      );
      expect(container.textContent?.length).toBeGreaterThan(5);
      noCjk(container.textContent);
      unmount();
    }
  });

  it("the_approval_and_loop_cards_have_no_chinese", () => {
    setLang("en");
    const { container } = render(
      <>
        <ApprovalCard card={approval} turnId={1} botName="Bot" />
        <LimitCard
          card={{ kind: "limit", steps: 8000, limit: 8000 }}
          onDecide={() => {}}
        />
        <StuckCard
          card={{
            kind: "stuck",
            reason: "going in circles",
            summary: "s",
            tried: "t",
            why: "w",
            methods: ["a", "b"],
            need: "n",
          }}
          onDecide={() => {}}
        />
        <ResumeCard
          tools={[{ name: "shell", state: "maybe" }]}
          onResume={() => {}}
        />
        <SelectPanel text="words" done={() => {}} />
        <ReplyBar who="Bot" text="quoted" onCancel={() => {}} />
      </>,
    );
    noCjk(container.textContent);
    noCjk(
      [...container.querySelectorAll("[aria-label],[title],[placeholder]")]
        .map((e) =>
          [
            e.getAttribute("aria-label"),
            e.getAttribute("title"),
            e.getAttribute("placeholder"),
          ].join(" "),
        )
        .join(" "),
    );
  });
});

describe("server text in english", () => {
  it("coded_notes_and_errors_are_translated_by_the_web", () => {
    setLang("en");
    const coded = (code: string) =>
      `@i18n:${JSON.stringify({ code, params: {} })}`;
    const { container } = render(
      <Messages
        items={[
          user,
          answer({
            notes: [coded("note_no_vision")],
            error: { kind: "other", message: coded("agent_no_answer") },
          }),
        ]}
        pending={[]}
        onRetry={() => {}}
      />,
    );
    noCjk(container.textContent);
    expect(container.textContent).not.toContain("@i18n:");
  });
});

describe("the editors in english", () => {
  const face = {
    shape: "cat",
    accessory: null,
    color: "#ffc8dd",
    eyes: "dot",
    mouth: "smile",
  };

  it("the_face_editor_and_gallery_have_no_chinese", () => {
    setLang("en");
    const { container } = render(
      <FaceEditor face={face} name="Bot" close={() => {}} save={() => {}} />,
    );
    expect(container.textContent).toContain("Wardrobe");
    noCjk(container.textContent);
    noCjk(
      [...container.querySelectorAll("[aria-label],[title]")]
        .map(
          (e) => `${e.getAttribute("aria-label")} ${e.getAttribute("title")}`,
        )
        .join(" "),
    );
    cleanup();
    const gal = render(<FaceGallery />);
    noCjk(gal.container.textContent);
  });

  it("the_secret_dialogs_have_no_chinese", () => {
    setLang("en");
    const secret = {
      id: 1,
      kind: "command_key" as const,
      name: "github",
      env_name: "GITHUB_TOKEN",
      hint: "",
      bots: [],
      used_by: [],
      meta: {},
      created_ms: at,
      updated_ms: at,
      last_used: null,
    };
    const a = render(
      <SecretDialog
        secret={null}
        bots={[]}
        onClose={() => {}}
        onSaved={() => {}}
      />,
    );
    noCjk(a.container.textContent);
    cleanup();
    const b = render(
      <DeleteSecretDialog
        secret={secret}
        onClose={() => {}}
        onDeleted={() => {}}
      />,
    );
    noCjk(b.container.textContent);
  });
});
