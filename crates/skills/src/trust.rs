//! Allow rules made from a skill: its scripts (FR-skill-16) and its `allowed-tools` (FR-skill-17).

use std::path::Path;

use anybot_store::{Db, GateRule, NewGateRule};

use crate::error::Result;
use crate::{cache, format};

pub mod shared;

/// What was done for a skill: the rules added and the entries that cannot be one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Made {
    /// The rules that did not exist yet and were added.
    pub rules: Vec<GateRule>,
    /// `allowed-tools` entries that name no particular command, so no rule is made.
    pub skipped: Vec<String>,
}

fn allow(category: &str, action: &str, target: String, note: String) -> NewGateRule {
    NewGateRule {
        category: category.into(),
        action: action.into(),
        target,
        machine: "*".into(),
        result: "allow".into(),
        note,
        enabled: true,
        hook: Default::default(),
    }
}

/// Take back what trusting a skill allowed, everywhere (the template and every Bot): a deleted skill leaves no
/// allow rule behind; brought back from the recently deleted, it has to be trusted again (user 12-05).
pub async fn forget(db: &Db, name: &str) -> Result<usize> {
    let notes = vec![format!("skill-trust:{name}"), format!("skill-tools:{name}")];
    Ok(db.gate_delete_noted(notes).await?)
}

/// The program that runs a script, by its extension.
fn interpreter(path: &str) -> Option<&'static str> {
    match path.rsplit('.').next()? {
        "py" => Some("python3"),
        "sh" => Some("bash"),
        "js" | "mjs" => Some("node"),
        _ => None,
    }
}

/// The rules that let a Bot run the scripts of one skill from its cache
/// folder and read what is in it, and nothing outside it (FR-skill-16).
pub fn script_rules(dir: &Path, name: &str, scripts: &[String]) -> Vec<NewGateRule> {
    let note = format!("skill-trust:{name}");
    let at = dir.display();
    let mut out = vec![allow("file", "read", format!("{at}/**"), note.clone())];
    for s in scripts {
        if let Some(prog) = interpreter(s) {
            out.push(allow(
                "command",
                "run",
                format!("{prog} {at}/{s}"),
                note.clone(),
            ));
        }
    }
    out
}

/// A `Bash(git status:*)` entry as the command it names; `None` for anything
/// that does not name one (a bare `Bash` would be every command).
pub fn command_of(entry: &str) -> Option<String> {
    let inner = entry
        .trim()
        .strip_prefix("Bash(")
        .or_else(|| entry.trim().strip_prefix("shell("))?
        .strip_suffix(')')?;
    let cmd = inner
        .trim_end_matches('*')
        .trim_end_matches(':')
        .trim()
        .to_owned();
    (!cmd.is_empty()).then_some(cmd)
}

/// The rules for the entries of `allowed-tools`, and the entries left out.
pub fn tool_rules(name: &str, tools: &[String]) -> (Vec<NewGateRule>, Vec<String>) {
    let note = format!("skill-tools:{name}");
    let mut rules = Vec::new();
    let mut skipped = Vec::new();
    for t in tools {
        match command_of(t) {
            Some(c) => rules.push(allow("command", "run", c, note.clone())),
            None => skipped.push(t.clone()),
        }
    }
    (rules, skipped)
}

async fn add_new(db: &Db, bot: i64, rules: Vec<NewGateRule>) -> Result<Vec<GateRule>> {
    let have = db.gate_rules(bot).await?;
    let mut added = Vec::new();
    for r in rules {
        let same = |h: &GateRule| {
            (&h.category, &h.action, &h.target, &h.result)
                == (&r.category, &r.action, &r.target, &r.result)
        };
        if have.iter().chain(added.iter()).any(same) {
            continue;
        }
        added.push(db.gate_add_rule(bot, r).await?);
    }
    Ok(added)
}

/// 「Trust this skill's scripts」: allow rules for `bot`, only for the cache folder of skill `id`.
pub async fn trust_scripts(db: &Db, data: &Path, id: i64, bot: i64) -> Result<Option<Made>> {
    let Some(skill) = db.skill_get(id).await? else {
        return Ok(None);
    };
    let (dir, _) = cache::ensure(db, data, id).await?;
    let scripts: Vec<String> = db
        .skill_files(id, None)
        .await?
        .into_iter()
        .map(|f| f.path)
        .filter(|p| p.starts_with("scripts/"))
        .collect();
    let rules = add_new(db, bot, script_rules(&dir, &skill.name, &scripts)).await?;
    Ok(Some(Made {
        rules,
        skipped: Vec::new(),
    }))
}

/// What a skill's `SKILL.md` lists as `allowed-tools`.
pub async fn allowed_tools(db: &Db, id: i64) -> Result<Vec<String>> {
    let md = db.skill_file(id, "SKILL.md").await?;
    Ok(md
        .map(|f| {
            format::split(&String::from_utf8_lossy(&f.content))
                .0
                .allowed_tools
        })
        .unwrap_or_default())
}

/// 「Add rules like this」: allow rules for the commands `allowed-tools` names.
pub async fn trust_tools(db: &Db, id: i64, bot: i64) -> Result<Option<Made>> {
    let Some(skill) = db.skill_get(id).await? else {
        return Ok(None);
    };
    let tools = allowed_tools(db, id).await?;
    let (rules, skipped) = tool_rules(&skill.name, &tools);
    Ok(Some(Made {
        rules: add_new(db, bot, rules).await?,
        skipped,
    }))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use anybot_store::{NewSkill, SkillFile};

    use super::*;

    // FR-skill-16
    #[test]
    fn script_rules_name_only_the_cache_folder_of_the_skill() {
        let dir = PathBuf::from("/data/skills-cache/7");
        let r = script_rules(
            &dir,
            "xlsx",
            &[
                "scripts/a.py".into(),
                "scripts/b.sh".into(),
                "scripts/c.txt".into(),
            ],
        );
        let targets: Vec<&str> = r.iter().map(|r| r.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "/data/skills-cache/7/**",
                "python3 /data/skills-cache/7/scripts/a.py",
                "bash /data/skills-cache/7/scripts/b.sh",
            ]
        );
        assert!(r.iter().all(|r| r.result == "allow"));
        assert!(r.iter().all(|r| !r.target.contains("..")));
    }

    // FR-skill-17
    #[test]
    fn allowed_tools_that_name_a_command_become_rules_and_the_rest_are_only_listed() {
        let tools: Vec<String> = ["Bash(git status:*)", "Bash", "Read", "Bash(npm run build)"]
            .map(String::from)
            .into();
        let (rules, skipped) = tool_rules("s", &tools);
        let t: Vec<&str> = rules.iter().map(|r| r.target.as_str()).collect();
        assert_eq!(t, ["git status", "npm run build"]);
        assert_eq!(skipped, ["Bash", "Read"]);
    }

    // FR-skill-16, FR-skill-17
    #[tokio::test]
    async fn trusting_twice_adds_each_rule_once() {
        let s = anybot_tools::test_support::setup("skills-trust", 0).await;
        let md = "---\nname: t\ndescription: d\nallowed-tools: \"Bash(frobnicate:*)\"\n---\nx";
        let (id, _) =
            s.db.skill_save(NewSkill {
                id: None,
                name: "t".into(),
                description: "d".into(),
                source: "manual".into(),
                builtin_key: None,
                note: String::new(),
                files: vec![
                    SkillFile::new("SKILL.md", md.as_bytes().to_vec()),
                    SkillFile::new("scripts/run.py", b"print(1)".to_vec()),
                ],
            })
            .await
            .unwrap();
        let data = anybot_tools::paths::data_dir(&s.db);
        let first = trust_scripts(&s.db, &data, id, s.bot)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.rules.len(), 2);
        let again = trust_scripts(&s.db, &data, id, s.bot)
            .await
            .unwrap()
            .unwrap();
        assert!(again.rules.is_empty());
        let tools = trust_tools(&s.db, id, s.bot).await.unwrap().unwrap();
        assert_eq!(tools.rules.len(), 1);
        assert_eq!(tools.rules[0].target, "frobnicate");
        assert!(trust_tools(&s.db, 999, s.bot).await.unwrap().is_none());
    }
}
