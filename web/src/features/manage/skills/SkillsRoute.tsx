import { AddSkill } from "./AddSkill";
import { SkillDetailPage } from "./SkillDetailPage";
import { SkillList } from "./SkillList";
import "./skills.css";

/** `#/manage/skills` the library, `…/add` bringing one in, `…/<id>` one skill. */
export function SkillsRoute({ sub }: { sub?: string }) {
  if (sub === "add") return <AddSkill />;
  const id = Number(sub);
  if (Number.isInteger(id) && id > 0)
    return <SkillDetailPage key={id} id={id} />;
  return <SkillList />;
}
