//! `use_skill`: read a skill's way of doing things (FR-skill-12, 15).

use anybot_store::SkillRow;
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::{args, cache, format, index, words};

/// The biggest attached file handed to the model directly (FR-skill-12).
pub const MAX_FILE_BYTES: usize = 256 * 1024;

/// The tool `use_skill(name, file?, arguments?)`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UseSkill;

fn arg<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The offered skill with exactly this name, ignoring case.
fn find<'a>(offered: &'a [SkillRow], name: &str) -> Option<&'a SkillRow> {
    let want = name.to_lowercase();
    offered.iter().find(|s| s.name.to_lowercase() == want)
}

/// Whether the person's latest message in the thread starts with `/name`.
async fn typed_by_person(ctx: &ToolContext, name: &str) -> bool {
    let said = ctx
        .db
        .thread_events_of_kind(ctx.thread_id, "chat.user", 0, u64::MAX)
        .await
        .unwrap_or_default();
    let Some(last) = said.last() else {
        return false;
    };
    let body: Value = serde_json::from_str(&last.data.body).unwrap_or(Value::Null);
    let text = body.get("text").and_then(Value::as_str).unwrap_or("");
    text.trim_start()
        .strip_prefix('/')
        .and_then(|r| r.split_whitespace().next())
        .is_some_and(|typed| typed.eq_ignore_ascii_case(name))
}

async fn read_file(skill: &SkillRow, file: &str, ctx: &ToolContext) -> ToolOutput {
    let Ok(files) = ctx.db.skill_files(skill.id, None).await else {
        return ToolOutput::error(words::NO_NAME);
    };
    let Some(f) = files.iter().find(|f| f.path == file) else {
        let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
        return ToolOutput::error(words::no_file(&skill.name, file, &paths));
    };
    let on_disk = || async {
        let data = anybot_tools::paths::data_dir(&ctx.db);
        let dir = cache::ensure(&ctx.db, &data, skill.id).await.ok()?.0;
        Some(dir.join(&f.path).display().to_string())
    };
    if f.content.len() > MAX_FILE_BYTES {
        let at = on_disk().await.unwrap_or_default();
        return ToolOutput::ok(words::file_too_big(file, f.content.len(), &at));
    }
    match std::str::from_utf8(&f.content) {
        Ok(text) => ToolOutput::ok(text),
        Err(_) => ToolOutput::ok(words::binary_file(
            file,
            &on_disk().await.unwrap_or_default(),
        )),
    }
}

async fn read_skill(skill: &SkillRow, arguments: &str, ctx: &ToolContext) -> ToolOutput {
    let Ok(files) = ctx.db.skill_files(skill.id, None).await else {
        return ToolOutput::error(words::NO_NAME);
    };
    let Some(md) = files.iter().find(|f| f.path == "SKILL.md") else {
        return ToolOutput::error(words::no_file(&skill.name, "SKILL.md", &[]));
    };
    let text = String::from_utf8_lossy(&md.content);
    let (meta, body) = format::split(&text);
    let mut out = args::substitute(body.trim_start(), arguments, &meta.arguments);
    let others: Vec<String> = files
        .iter()
        .filter(|f| f.path != "SKILL.md")
        .map(|f| f.path.clone())
        .collect();
    if !others.is_empty() {
        let data = anybot_tools::paths::data_dir(&ctx.db);
        match cache::ensure(&ctx.db, &data, skill.id).await {
            Ok((dir, _)) => out.push_str(&words::files_note(&dir.display().to_string(), &others)),
            Err(_) => out.push_str(words::CACHE_FAILED),
        }
    }
    // a failed count must not fail the read
    let _ = ctx
        .db
        .skill_used_in_turn(
            skill.id,
            ctx.bot_id,
            ctx.thread_id,
            Some(ctx.turn_id),
            Some(skill.version),
        )
        .await;
    if let Ok(stats) = ctx.db.skill_stats(skill.id).await
        && stats.needs_attention()
    {
        out.push_str(&words::failing_warning(stats.fail_streak));
    }
    ToolOutput::ok(out)
}

impl Tool for UseSkill {
    fn name(&self) -> &str {
        "use_skill"
    }

    fn description(&self) -> &str {
        words::USE_DESC
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": words::USE_NAME },
                "file": { "type": "string", "description": words::USE_FILE },
                "arguments": { "type": "string", "description": words::USE_ARGS },
            },
            "required": ["name"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let Some(name) = arg(&args, "name") else {
                return ToolOutput::error(words::NO_NAME);
            };
            let offered = index::offered(&ctx.db, ctx.bot_id).await;
            let Some(skill) = find(&offered, name) else {
                let known: Vec<String> = offered.iter().map(|s| s.name.clone()).collect();
                return ToolOutput::error(words::not_found(name, &known));
            };
            if index::is_manual(&ctx.db, skill.id).await
                && !typed_by_person(&ctx, &skill.name).await
            {
                return ToolOutput::error(words::manual_only(&skill.name));
            }
            let out = match arg(&args, "file") {
                Some(file) => read_file(skill, file, &ctx).await,
                None => read_skill(skill, arg(&args, "arguments").unwrap_or(""), &ctx).await,
            };
            out.with_detail(json!({ "kind": "skill", "skill_id": skill.id, "skill": skill.name }))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use anybot_store::{NewSkill, SkillFile};
    use anybot_tools::test_support::{Setup, setup};

    use super::*;

    fn skill(name: &str, md: &str, extra: Vec<SkillFile>) -> NewSkill {
        let mut files = vec![SkillFile::new("SKILL.md", md.as_bytes().to_vec())];
        files.extend(extra);
        NewSkill {
            id: None,
            name: name.into(),
            description: format!("{name} 做法"),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files,
        }
    }

    async fn call(s: &Setup, args: Value) -> ToolOutput {
        let (ctx, _stop) = s.ctx("c1");
        UseSkill.run(args, ctx).await
    }

    // FR-skill-12
    #[tokio::test]
    async fn the_name_must_match_exactly_but_not_the_case() {
        let s = setup("use-skill-name", 0).await;
        let md = "---\nname: xlsx\ndescription: d\n---\n# 做 Excel";
        s.db.skill_save(skill("xlsx", md, vec![])).await.unwrap();
        s.db.skill_save(skill("pdf", "x", vec![])).await.unwrap();
        let ok = call(&s, json!({ "name": "XLSX" })).await;
        assert!(!ok.is_error);
        assert_eq!(ok.text, "# 做 Excel");
        assert_eq!(ok.detail.as_ref().unwrap()["skill"], "xlsx");
        let miss = call(&s, json!({ "name": "xlsx2" })).await;
        assert!(miss.is_error);
        assert!(
            miss.text.contains("沒有") && miss.text.contains("pdf、xlsx"),
            "{}",
            miss.text
        );
        assert!(
            call(&s, json!({ "name": "xls" })).await.is_error,
            "no fuzzy match"
        );
        assert!(call(&s, json!({})).await.is_error);
    }

    // FR-skill-12, FR-skill-10
    #[tokio::test]
    async fn a_skill_that_is_off_is_not_found_and_not_listed() {
        let s = setup("use-skill-off", 0).await;
        let (a, _) = s.db.skill_save(skill("a", "x", vec![])).await.unwrap();
        s.db.skill_save(skill("b", "x", vec![])).await.unwrap();
        s.db.skill_set_enabled(a, false).await.unwrap();
        let out = call(&s, json!({ "name": "a" })).await;
        assert!(out.is_error);
        assert!(out.text.ends_with('b'), "{}", out.text);
    }

    // FR-skill-12
    #[tokio::test]
    async fn a_file_is_read_up_to_256_kb_and_a_big_one_gives_its_path() {
        let s = setup("use-skill-file", 0).await;
        let small = SkillFile::new("references/guide.md", "細節".as_bytes().to_vec());
        let big = SkillFile::new("assets/big.txt", vec![b'a'; MAX_FILE_BYTES + 1]);
        let bin = SkillFile::new("assets/x.bin", vec![0xff, 0xfe, 0x00]);
        s.db.skill_save(skill("a", "x", vec![small, big, bin]))
            .await
            .unwrap();
        let text = call(&s, json!({ "name": "a", "file": "references/guide.md" })).await;
        assert_eq!(text.text, "細節");
        let at = call(&s, json!({ "name": "a", "file": "assets/big.txt" })).await;
        assert!(at.text.contains("skills-cache"), "{}", at.text);
        assert!(!at.text.contains("aaaa"));
        let b = call(&s, json!({ "name": "a", "file": "assets/x.bin" })).await;
        assert!(b.text.contains("skills-cache"));
        let miss = call(&s, json!({ "name": "a", "file": "nope.md" })).await;
        assert!(miss.is_error && miss.text.contains("references/guide.md"));
    }

    // FR-skill-2
    #[tokio::test]
    async fn reading_the_skill_puts_its_files_on_disk_and_counts_a_use() {
        let s = setup("use-skill-use", 0).await;
        let script = SkillFile::new("scripts/run.py", b"print(1)".to_vec());
        let (id, _) =
            s.db.skill_save(skill("a", "do it", vec![script]))
                .await
                .unwrap();
        let out = call(&s, json!({ "name": "a" })).await;
        assert!(out.text.starts_with("do it") && out.text.contains("scripts/run.py"));
        let dir = cache::folder(&anybot_tools::paths::data_dir(&s.db), id);
        assert!(dir.join("scripts/run.py").exists());
        let row = s.db.skill_get(id).await.unwrap().unwrap();
        assert_eq!((row.uses, row.last_thread_id), (1, Some(s.thread)));
        // reading an attachment is not a use of the skill
        call(&s, json!({ "name": "a", "file": "scripts/run.py" })).await;
        assert_eq!(s.db.skill_get(id).await.unwrap().unwrap().uses, 1);
    }

    async fn person_says(s: &Setup, text: &str) {
        let mut e =
            anybot_store::NewEvent::new("chat.user", "user", json!({ "text": text }).to_string());
        e.bot_id = Some(s.bot);
        e.thread_id = Some(s.thread);
        e.turn_id = Some(1);
        s.db.append(e).await.unwrap();
    }

    #[tokio::test]
    async fn a_manual_skill_is_read_only_when_the_person_typed_its_name() {
        let s = setup("use-skill-manual", 0).await;
        let md = "---\nname: m\ndescription: d\ninvoke: manual\n---\nplan first";
        s.db.skill_save(skill("m", md, vec![])).await.unwrap();
        person_says(&s, "please plan this").await;
        let refused = call(&s, json!({ "name": "m" })).await;
        assert!(
            refused.is_error && refused.text.contains("/m"),
            "{}",
            refused.text
        );
        person_says(&s, "/M the task").await;
        let ok = call(&s, json!({ "name": "m", "arguments": "the task" })).await;
        assert!(!ok.is_error, "{}", ok.text);
        assert!(ok.text.starts_with("plan first"));
    }

    // FR-skill-15
    #[tokio::test]
    async fn arguments_go_into_the_text() {
        let s = setup("use-skill-args", 0).await;
        let md =
            "---\nname: a\ndescription: d\nargument-hint: \"[src] [dst]\"\n---\nfrom $src to $dst";
        s.db.skill_save(skill("a", md, vec![])).await.unwrap();
        let out = call(&s, json!({ "name": "a", "arguments": "x.csv y.xlsx" })).await;
        assert_eq!(out.text, "from x.csv to y.xlsx");
    }

    // NFR-skill-1
    #[tokio::test]
    async fn reading_is_fast_and_the_first_cache_is_quick() {
        let s = setup("use-skill-speed", 0).await;
        let blob = SkillFile::new("assets/blob.bin", vec![7; 8 * 1024 * 1024]);
        s.db.skill_save(skill("a", "x", vec![blob])).await.unwrap();
        let t = Instant::now();
        call(&s, json!({ "name": "a" })).await;
        assert!(
            t.elapsed().as_millis() < 500,
            "first cache {:?}",
            t.elapsed()
        );
        let plain = setup("use-skill-speed2", 0).await;
        plain.db.skill_save(skill("p", "x", vec![])).await.unwrap();
        // the best of three, so a busy machine does not fail it
        let mut best = u128::MAX;
        for _ in 0..3 {
            let t = Instant::now();
            call(&plain, json!({ "name": "p" })).await;
            best = best.min(t.elapsed().as_millis());
        }
        assert!(best < 50, "read {best} ms");
    }

    // INV-evo-3
    #[tokio::test]
    async fn use_skill_warns_after_consecutive_failures_and_clears_on_new_version() {
        let s = setup("use-skill-warn", 0).await;
        let (id, _) =
            s.db.skill_save(skill("flaky", "old steps", vec![]))
                .await
                .unwrap();
        for turn in 1..=3 {
            s.db.skill_used_in_turn(id, s.bot, s.thread, Some(turn), Some(1))
                .await
                .unwrap();
            s.db.skill_settle_turn(s.thread, turn, "failed")
                .await
                .unwrap();
        }
        let warned = call(&s, json!({ "name": "flaky" })).await;
        assert!(
            warned.text.contains("連續失敗 3 次"),
            "expected warning in {}",
            warned.text
        );
        let log = s.db.skill_use_log(id, 1).await.unwrap();
        assert_eq!(log[0].skill_version, Some(1));
        assert!(log[0].turn_id.is_some());

        // Upgrading to v2 resets the current-version streak and removes the warning
        let mut v2 = skill("flaky", "new steps", vec![]);
        v2.id = Some(id);
        s.db.skill_save(v2).await.unwrap();
        let clean = call(&s, json!({ "name": "flaky" })).await;
        assert!(!clean.text.contains("連續失敗"), "{}", clean.text);
    }
}
