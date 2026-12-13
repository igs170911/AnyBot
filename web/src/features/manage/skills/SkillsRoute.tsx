import { Activity } from "react";
import { AddSkill } from "./AddSkill";
import { SkillDetailPage } from "./SkillDetailPage";
import { SkillList } from "./SkillList";
import "./skills.css";

/** `#/manage/skills` the library, `…/add` bringing one in, `…/<id>` one skill. */
export function SkillsRoute({ sub }: { sub?: string }) {
  const id = Number(sub);
  const detail =
    sub === "add" ? (
      <AddSkill />
    ) : Number.isInteger(id) && id > 0 ? (
      <SkillDetailPage key={id} id={id} />
    ) : null;
  return (
    <>
      <Activity mode={detail ? "hidden" : "visible"}>
        <SkillList />
      </Activity>
      {detail}
    </>
  );
}
