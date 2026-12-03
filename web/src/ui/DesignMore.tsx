import { Copy } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../avatar/BotFace";
import { FACE_COLORS } from "../avatar/faces";
import { useT } from "../i18n";
import type { AgentTemplate, Change, Provider } from "../lib/api";
import { AbilityCards, ToolToggles } from "./AbilityCards";
import { AgentCardGrid, AgentResult } from "./AgentCards";
import { BotDeleteDialog } from "./BotDelete";
import { BotPill } from "./BotPill";
import { Button } from "./Button";
import { ChangeHistory } from "./ChangeHistory";
import { ChoiceList } from "./ChoiceList";
import { MENU, MenuItem, MenuNote, MenuSep, MenuSub } from "./Menu";
import { ModeLine } from "./ModeLine";
import { ModelCard } from "./ModelCard";
import { ModelPicker } from "./ModelPicker";
import { Page } from "./Page";
import { Section } from "./Section";
import { ToastHost } from "./Toast";
import { saving } from "./toastStore";

const AGENTS: AgentTemplate[] = [
  {
    kind: "sample",
    name: "Sample",
    command: "sample --acp",
    program: "sample",
    login: "sample login",
    downloads: false,
    installed: true,
  },
];

const SAMPLE_FACE = {
  shape: "blob",
  accessory: null,
  color: FACE_COLORS[0] ?? "",
};

const SERVICE: Provider = {
  id: 1,
  name: "Sample",
  protocol: "openai",
  base_url: "https://api.example.com/v1",
  mode: "api",
  agent_kind: null,
  launch: null,
  test_state: null,
  test_message: null,
  level: null,
  command: null,
  login: null,
  locality: "cloud",
  models: ["sample-model"],
  model_count: 1,
  last_test_ok: null,
  has_key: false,
  plan: null,
};

const CHANGES: Change[] = [
  {
    seq: 1,
    at_ms: 1_700_000_000_000,
    actor: "me",
    kind: "setting",
    key: "bot.sample",
    before: false,
    after: true,
    restorable: false,
  },
];

/** The `#/design` samples of the page frame, menu parts, toast host and Bot-settings parts. */
export function DesignMore() {
  const t = useT();
  const [del, setDel] = useState(false);
  return (
    <>
      <section className="ds-card ds-wide">
        <h2>{t("ui.design.moreFrame")}</h2>
        <div className="ds-frame">
          <Page
            kind="settings"
            title={t("ui.design.moreFrameTitle")}
            back={{ label: t("ui.design.moreFrameBack"), href: "#/design" }}
          >
            <Section title={t("ui.design.sampleSection")}>
              <ModeLine id={0} settings={{}} />
            </Section>
          </Page>
        </div>
      </section>
      <section className="ds-card">
        <h2>{t("ui.design.moreMenu")}</h2>
        <div className={`${MENU} ds-static`} role="menu">
          <MenuItem
            icon={Copy}
            label={t("ui.design.moreMenuItem")}
            end={t("ui.design.moreMenuEnd")}
          />
          <MenuItem
            icon={Copy}
            label={t("ui.design.moreMenuMove")}
            sub={{ open: true }}
          />
          <MenuSub label={t("ui.design.moreMenuMove")}>
            <MenuItem icon={Copy} label={t("ui.design.moreMenuTo")} />
          </MenuSub>
          <MenuSep />
          <MenuNote icon={Copy}>{t("ui.design.moreMenuNote")}</MenuNote>
        </div>
        <h2>{t("ui.design.moreToast")}</h2>
        <div className="ds-row">
          <Button onClick={() => void saving(() => Promise.resolve())}>
            {t("ui.design.moreToastShow")}
          </Button>
        </div>
        <ToastHost />
      </section>
      <section className="ds-card">
        <h2>{t("ui.design.moreAgents")}</h2>
        <AgentCardGrid
          agents={AGENTS}
          chosen={null}
          results={{}}
          onPick={() => undefined}
        />
        <AgentResult
          r={{ state: "ok", level: "B", agent: null, message: "" }}
        />
        <AgentResult
          r={{
            state: "missing",
            level: "C",
            agent: null,
            message: t("ui.design.moreAgentFail"),
          }}
        />
        <h2>{t("ui.design.moreDeleteBot")}</h2>
        <div className="ds-row">
          <Button onClick={() => setDel(true)}>
            {t("ui.design.moreDeleteOpen")}
          </Button>
        </div>
        {del ? (
          <BotDeleteDialog
            name={t("ui.design.moreAgentName")}
            threads={3}
            cancel={() => setDel(false)}
            confirm={() => setDel(false)}
          />
        ) : null}
      </section>
      <section className="ds-card ds-wide">
        <h2>{t("ui.design.moreBot")}</h2>
        <ToolToggles settings={{}} set={() => undefined} />
        <AbilityCards settings={{}} set={() => undefined} />
        <h2>{t("ui.design.moreHistory")}</h2>
        <ChangeHistory
          load={() => Promise.resolve(CHANGES)}
          reverted={() => undefined}
        />
        <h2>{t("ui.design.morePill")}</h2>
        <div className="ds-row">
          <BotPill
            face={<BotFace face={SAMPLE_FACE} scale={1.5} />}
            name={t("ui.design.moreAgentName")}
          />
        </div>
        <h2>{t("ui.design.moreChoices")}</h2>
        <ChoiceList
          label={t("ui.design.moreChoices")}
          items={[
            { key: "a", text: t("ui.design.optionA") },
            { key: "b", text: t("ui.design.optionB") },
            { key: "c", text: t("ui.design.optionC") },
          ]}
          onPick={() => undefined}
        />
        <h2>{t("ui.design.moreModels")}</h2>
        <ModelPicker
          label={t("ui.design.moreModelService")}
          providers={[SERVICE]}
          value={null}
          onPick={() => undefined}
          onManual={() => undefined}
        />
        <ModelCard id={0} initial={{ main: null, fallbacks: [] }} />
      </section>
    </>
  );
}
