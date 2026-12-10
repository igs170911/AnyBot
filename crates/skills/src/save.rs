//! `save_skill`: a Bot offers what it learned as a skill (FR-skill-18). It only
//! makes a waiting skill; the user sees the card in the chat and presses 「save」.

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::pack::Incoming;
use crate::{pending, words};

/// The tool `save_skill(name, description, instructions, files?)`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SaveSkill;

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// A SKILL.md from the three fields (the description on one line).
pub fn skill_md(name: &str, description: &str, instructions: &str) -> String {
    skill_md_with(name, description, instructions, false)
}

/// Like [`skill_md`]; `manual` adds `invoke: manual`.
fn skill_md_with(name: &str, description: &str, instructions: &str, manual: bool) -> String {
    let one_line = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let invoke = if manual { "invoke: manual\n" } else { "" };
    format!("---\nname: {name}\ndescription: {one_line}\n{invoke}---\n{instructions}\n")
}

fn extra_files(args: &Value) -> Vec<Incoming> {
    args.get("files")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|f| {
                    Some(Incoming::new(
                        text(f, "path")?,
                        f.get("content")?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Tool for SaveSkill {
    fn name(&self) -> &str {
        "save_skill"
    }

    fn description(&self) -> &str {
        words::SAVE_DESC
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": words::SAVE_NAME },
                "description": { "type": "string", "description": words::SAVE_DESCRIPTION },
                "instructions": { "type": "string", "description": words::SAVE_INSTRUCTIONS },
                "invoke": { "type": "string", "enum": ["auto", "manual"], "description": words::SAVE_INVOKE },
                "files": {
                    "type": "array",
                    "description": words::SAVE_FILES,
                    "items": {
                        "type": "object",
                        "properties": {
                            "path": { "type": "string" },
                            "content": { "type": "string" },
                        },
                        "required": ["path", "content"],
                    },
                },
            },
            "required": ["name", "description", "instructions"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let (Some(name), Some(desc), Some(how)) = (
                text(&args, "name"),
                text(&args, "description"),
                text(&args, "instructions"),
            ) else {
                return ToolOutput::error(words::SAVE_NEEDS);
            };
            let manual = text(&args, "invoke") == Some("manual");
            let md = skill_md_with(name, desc, how, manual);
            let mut files = vec![Incoming::new("SKILL.md", md)];
            files.extend(extra_files(&args));
            let bot = ctx.bot_id.to_string();
            match pending::stage(&ctx.db, "bot", &bot, None, files).await {
                Ok(id) => ToolOutput::ok(words::saved_draft(name))
                    .with_detail(json!({ "kind": "skill_save", "pending_id": id, "skill": name })),
                Err(e) => ToolOutput::error(e.to_string()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::setup;

    use super::*;

    // FR-skill-18, NFR-skill-5
    #[tokio::test]
    async fn a_draft_waits_and_nothing_is_in_the_library() {
        let s = setup("save-skill", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        let out = SaveSkill
            .run(
                json!({
                    "name": "weekly", "description": "每週\n報表", "instructions": "步驟一",
                    "files": [{ "path": "scripts/run.py", "content": "print(1)" }],
                }),
                ctx,
            )
            .await;
        assert!(!out.is_error, "{}", out.text);
        let d = out.detail.unwrap();
        assert_eq!(d["kind"], "skill_save");
        let id = d["pending_id"].as_i64().unwrap();
        assert!(s.db.skills_list(false).await.unwrap().is_empty());
        let card = pending::card(&s.db, id).await.unwrap().unwrap();
        assert_eq!(card.pending.description, "每週 報表");
        assert_eq!(card.files.len(), 2);
        assert_eq!(card.pending.source, "bot");
    }

    #[test]
    fn a_manual_skill_is_written_with_invoke_manual() {
        let md = skill_md_with("a", "d", "x", true);
        assert!(crate::format::parse(&md).unwrap().manual);
        assert!(
            !crate::format::parse(&skill_md("a", "d", "x"))
                .unwrap()
                .manual
        );
    }

    // FR-skill-18
    #[tokio::test]
    async fn a_missing_field_or_a_bad_name_is_an_error() {
        let s = setup("save-skill-bad", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        assert!(SaveSkill.run(json!({ "name": "a" }), ctx).await.is_error);
        let (ctx, _stop) = s.ctx("c2");
        let bad = json!({ "name": "a/b", "description": "d", "instructions": "x" });
        assert!(SaveSkill.run(bad, ctx).await.is_error);
    }
}
