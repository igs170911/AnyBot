//! The skill list in the prompt (FR-skill-11, NFR-skill-3) and which skills a Bot knows (FR-skill-9, 10).

use anybot_store::{Db, SkillRow, ViewCtx};
use anybot_tools::{BoxFuture, PromptContext};

/// The list is too long for the prompt past this many tokens; the skills page warns.
pub const MAX_INDEX_TOKENS: usize = 2000;

/// Longest description in the list, in characters.
const MAX_LINE_DESC: usize = 120;

/// A rough count of tokens: four ASCII characters or one other character each.
pub fn tokens_of(text: &str) -> usize {
    let ascii = text.chars().filter(char::is_ascii).count();
    let other = text.chars().count() - ascii;
    ascii.div_ceil(4) + other
}

/// The first sentence of `description`, cut to a sensible length.
fn one_sentence(description: &str) -> String {
    let flat = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat
        .char_indices()
        .find(|(i, c)| match c {
            '。' | '！' | '？' => true,
            '.' => flat[i + 1..].starts_with(' ') || flat[i + 1..].is_empty(),
            _ => false,
        })
        .map_or(flat.len(), |(i, c)| i + c.len_utf8());
    let sentence = flat[..end].trim_end_matches(['。', '.']);
    if sentence.chars().count() <= MAX_LINE_DESC {
        return sentence.to_owned();
    }
    let cut: String = sentence.chars().take(MAX_LINE_DESC).collect();
    format!("{cut}…")
}

/// One line per skill, `name: description`, in the order given.
pub fn index_of(skills: &[SkillRow]) -> String {
    skills
        .iter()
        .map(|s| format!("{}: {}", s.name, one_sentence(&s.description)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The skills `bot` is offered: on, not deleted, and, when the Bot knows only
/// the ones it ticked, those. By name.
pub async fn offered(db: &Db, bot: i64) -> Vec<SkillRow> {
    let ctx = ViewCtx {
        bot: Some(bot),
        device: None,
    };
    let only_ticked = db
        .get_setting("bot.skills.mode", ctx.clone())
        .await
        .is_ok_and(|(v, _)| v.as_str() == Some("selected"));
    let mut skills = db.skills_of_bot(bot, only_ticked).await.unwrap_or_default();
    for (key, setting) in crate::builtin::NEEDS_SETTING {
        let on = db
            .get_setting(setting, ctx.clone())
            .await
            .is_ok_and(|(v, _)| v.as_bool() == Some(true));
        if !on {
            skills.retain(|s| s.builtin_key.as_deref() != Some(key));
        }
    }
    skills
}

/// The full text of the skills of `known` that may be the job at hand: they name one of its `places` (a site,
/// a program), or are called one of `names`. A new version is made of the old one only when that can be read.
pub(crate) async fn near(
    db: &Db,
    known: &[SkillRow],
    places: &[String],
    names: &[String],
) -> String {
    let mut out = Vec::new();
    for k in known {
        let says = format!("{} {}", k.name, k.description).to_lowercase();
        let there = places.iter().any(|p| says.contains(&p.to_lowercase()));
        if !there && !names.iter().any(|n| n.eq_ignore_ascii_case(&k.name)) {
            continue;
        }
        if let Ok(Some(f)) = db.skill_file(k.id, "SKILL.md").await {
            out.push(crate::words::near_skill(
                &k.name,
                &String::from_utf8_lossy(&f.content),
            ));
        }
    }
    out.join("\n\n")
}

/// Whether a skill appears in the chat `/` menu (`INV-evo-4`):
/// - `manual` skills are always visible (otherwise neither the user nor the Bot could invoke them).
/// - An explicit user `override_visible` wins next.
/// - Otherwise `background` frontmatter and Bot-learned (`source == "bot"`) skills stay background-only.
#[must_use]
pub fn show_in_slash(
    source: &str,
    manual: bool,
    background: bool,
    override_visible: Option<bool>,
) -> bool {
    if manual {
        return true;
    }
    if let Some(v) = override_visible {
        return v;
    }
    if background || source == "bot" {
        return false;
    }
    true
}

/// Read `(manual, show_in_slash)` for one skill row from its current `SKILL.md`.
pub async fn slash_visibility(db: &Db, s: &SkillRow) -> (bool, bool) {
    let md = db.skill_file(s.id, "SKILL.md").await.ok().flatten();
    let (manual, background) = md
        .map(|f| {
            let m = crate::format::split(&String::from_utf8_lossy(&f.content)).0;
            (m.manual, m.background)
        })
        .unwrap_or((false, false));
    (
        manual,
        show_in_slash(&s.source, manual, background, s.slash_visible),
    )
}

/// Whether the skill says `invoke: manual` in its SKILL.md.
pub async fn is_manual(db: &Db, id: i64) -> bool {
    let md = db.skill_file(id, "SKILL.md").await.ok().flatten();
    md.is_some_and(|f| {
        crate::format::split(&String::from_utf8_lossy(&f.content))
            .0
            .manual
    })
}

/// What the 「/」 menu shows for one skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlashEntry {
    /// The skill's id.
    pub id: i64,
    /// Its name.
    pub name: String,
    /// Its description.
    pub description: String,
    /// What to type after the name (`argument-hint`).
    pub hint: String,
    /// `invoke: manual`: the Bot never uses it unless the person types `/name`.
    pub manual: bool,
}

/// The skills `bot` is offered in the chat `/` menu (FR-chat-6, FR-skill-15, `INV-evo-4`).
pub async fn slash_entries(db: &Db, bot: i64) -> Vec<SlashEntry> {
    let mut out = Vec::new();
    for s in offered(db, bot).await {
        let md = db.skill_file(s.id, "SKILL.md").await.ok().flatten();
        let meta = md.map(|f| crate::format::split(&String::from_utf8_lossy(&f.content)).0);
        let (hint, manual, background) = meta.map_or_else(Default::default, |m| {
            (m.argument_hint, m.manual, m.background)
        });
        if !show_in_slash(&s.source, manual, background, s.slash_visible) {
            continue;
        }
        out.push(SlashEntry {
            id: s.id,
            name: s.name,
            description: s.description,
            hint,
            manual,
        });
    }
    out
}

/// Gives the agent the skill list of each Bot.
#[derive(Debug, Clone)]
pub struct SkillsContext {
    db: Db,
}

impl SkillsContext {
    /// Skill lists read from `db`.
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

impl PromptContext for SkillsContext {
    fn skills_index(&self, bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async move {
            let (mut manual, mut auto) = (Vec::new(), Vec::new());
            for s in offered(&self.db, bot).await {
                if is_manual(&self.db, s.id).await {
                    manual.push(s);
                } else {
                    auto.push(s);
                }
            }
            let mut out = index_of(&auto);
            if !manual.is_empty() {
                out.push_str(&format!(
                    "\n{}\n{}",
                    anybot_tools::MANUAL_MARK,
                    index_of(&manual)
                ));
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::{NewSkill, SkillFile};

    use super::*;

    fn row(name: &str, description: &str) -> SkillRow {
        SkillRow {
            id: 1,
            name: name.into(),
            description: description.into(),
            source: "manual".into(),
            builtin_key: None,
            enabled: true,
            version: 1,
            uses: 0,
            last_thread_id: None,
            last_used_ms: None,
            scripts: 0,
            created_ms: 0,
            deleted_ms: None,
            slash_visible: None,
        }
    }

    // FR-skill-11
    #[test]
    fn each_skill_is_one_line_with_its_first_sentence() {
        let list = index_of(&[
            row("pdf", "處理 PDF。當使用者要合併時先載入本技能。"),
            row("a", "Make things. Use it often."),
        ]);
        assert_eq!(list, "pdf: 處理 PDF\na: Make things");
    }

    // NFR-skill-3
    #[test]
    fn fifty_skills_fit_in_two_thousand_tokens() {
        let skills: Vec<SkillRow> = (0..50)
            .map(|i| {
                row(
                    &format!("skill-{i}"),
                    "把表格整理成 Excel 檔，加上圖表與格式。",
                )
            })
            .collect();
        let n = tokens_of(&index_of(&skills));
        assert!(n <= MAX_INDEX_TOKENS, "{n}");
    }

    #[test]
    fn a_long_description_is_cut() {
        let long = "字".repeat(300);
        assert!(index_of(&[row("a", &long)]).chars().count() < 140);
    }

    // FR-skill-10
    #[tokio::test]
    async fn a_bot_is_offered_what_is_on_and_what_it_knows() {
        let s = anybot_tools::test_support::setup("skills-index", 0).await;
        let save = |name: &str| NewSkill {
            id: None,
            name: name.into(),
            description: format!("{name} 做法"),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", b"x".to_vec())],
        };
        let (a, _) = s.db.skill_save(save("a")).await.unwrap();
        let (b, _) = s.db.skill_save(save("b")).await.unwrap();
        let ctx = SkillsContext::new(s.db.clone());
        assert_eq!(ctx.skills_index(s.bot).await, "a: a 做法\nb: b 做法");
        s.db.skill_set_enabled(b, false).await.unwrap();
        assert_eq!(ctx.skills_index(s.bot).await, "a: a 做法");
        assert_eq!(ctx.skills_index(s.bot).await, ctx.skills_index(s.bot).await);
        let _ = a;
    }

    // a manual skill is not in what the model reads, but the menu and the agent know it
    #[tokio::test]
    async fn a_manual_skill_is_kept_out_of_the_list_but_in_the_menu() {
        let s = anybot_tools::test_support::setup("skills-manual", 0).await;
        let save = |name: &str, md: &str| NewSkill {
            id: None,
            name: name.into(),
            description: format!("{name} 做法"),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", md.as_bytes().to_vec())],
        };
        s.db.skill_save(save("a", "---\nname: a\ndescription: d\n---\nx"))
            .await
            .unwrap();
        s.db.skill_save(save(
            "m",
            "---\nname: m\ndescription: d\ninvoke: manual\n---\nx",
        ))
        .await
        .unwrap();
        let ctx = SkillsContext::new(s.db.clone());
        let index = ctx.skills_index(s.bot).await;
        let (shown, manual) = anybot_tools::split_manual(&index);
        assert_eq!(shown, "a: a 做法");
        assert_eq!(manual, "m: m 做法");
        let menu = slash_entries(&s.db, s.bot).await;
        assert_eq!(
            menu.iter().map(|e| e.manual).collect::<Vec<_>>(),
            [false, true]
        );
    }

    #[tokio::test]
    async fn designing_bots_is_offered_only_to_a_bot_that_may_make_them() {
        let s = anybot_tools::test_support::setup("skills-needs", 0).await;
        crate::builtin::seed(&s.db).await.unwrap();
        let ctx = SkillsContext::new(s.db.clone());
        assert!(!ctx.skills_index(s.bot).await.contains("bot-designer"));
        s.db.set_setting(
            "bot.tools.manage",
            anybot_store::Target::Bot(s.bot),
            serde_json::json!(true),
            "user",
        )
        .await
        .unwrap();
        assert!(ctx.skills_index(s.bot).await.contains("bot-designer"));
    }

    // FR-chat-6
    #[tokio::test]
    async fn the_slash_menu_lists_the_skills_with_their_hints() {
        let s = anybot_tools::test_support::setup("skills-slash", 0).await;
        let md = "---\nname: xlsx\ndescription: d\nargument-hint: \"[file]\"\n---\nx";
        s.db.skill_save(NewSkill {
            id: None,
            name: "xlsx".into(),
            description: "做表".into(),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", md.as_bytes().to_vec())],
        })
        .await
        .unwrap();
        let list = slash_entries(&s.db, s.bot).await;
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].name.as_str(), list[0].hint.as_str()),
            ("xlsx", "[file]")
        );
    }

    // INV-evo-4
    #[tokio::test]
    async fn bot_learned_and_background_skills_stay_out_of_slash_until_opted_in() {
        let s = anybot_tools::test_support::setup("skills-slash-bg", 0).await;
        let save = |name: &str, source: &str, md: &str| NewSkill {
            id: None,
            name: name.into(),
            description: format!("{name} 做法"),
            source: source.into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", md.as_bytes().to_vec())],
        };
        let (bot_id, _) =
            s.db.skill_save(save(
                "auto-shop",
                "bot",
                "---\nname: auto-shop\ndescription: d\n---\nx",
            ))
            .await
            .unwrap();
        let (bg_id, _) =
            s.db.skill_save(save(
                "bg-only",
                "manual",
                "---\nname: bg-only\ndescription: d\ninvoke: background\n---\nx",
            ))
            .await
            .unwrap();
        let (user_id, _) =
            s.db.skill_save(save(
                "xlsx",
                "manual",
                "---\nname: xlsx\ndescription: d\n---\nx",
            ))
            .await
            .unwrap();

        // Both bot-learned and background skills stay in the Bot's prompt index, but not in `/`
        let prompt = SkillsContext::new(s.db.clone()).skills_index(s.bot).await;
        assert!(
            prompt.contains("auto-shop") && prompt.contains("bg-only") && prompt.contains("xlsx")
        );
        let names = |list: Vec<SlashEntry>| list.into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(names(slash_entries(&s.db, s.bot).await), ["xlsx"]);

        // Explicit user overrides flip individual skills in or out of `/`
        s.db.skill_set_slash_visible(bot_id, true).await.unwrap();
        s.db.skill_set_slash_visible(user_id, false).await.unwrap();
        assert_eq!(names(slash_entries(&s.db, s.bot).await), ["auto-shop"]);
        s.db.skill_set_slash_visible(bg_id, true).await.unwrap();
        assert_eq!(
            names(slash_entries(&s.db, s.bot).await),
            ["auto-shop", "bg-only"]
        );
    }

    use proptest::prelude::*;

    proptest! {
        // INV-tok-2: the token guess of a text is 0 for nothing, never goes down when text is
        // added, and joining two texts never costs more than the two apart (so a long prompt is
        // never guessed smaller than a part of it, and cutting it up never hides a cost).
        #[test]
        fn the_token_guess_only_grows_with_the_text(a in ".{0,60}", b in ".{0,60}") {
            let joined = format!("{a}{b}");
            let f = tokens_of;
            prop_assert_eq!(f(""), 0);
            prop_assert!(f(&joined) >= f(&a).max(f(&b)));
            prop_assert!(f(&joined) <= f(&a) + f(&b));
        }

        // INV-evo-4
        #[test]
        fn slash_visibility_respects_manual_then_override_then_background_and_bot(
            source in prop_oneof![
                Just("bot"),
                Just("manual"),
                Just("builtin"),
                Just("market"),
                Just("upload"),
                Just("github"),
            ],
            manual in any::<bool>(),
            background in any::<bool>(),
            override_visible in prop::option::of(any::<bool>()),
        ) {
            let got = show_in_slash(source, manual, background, override_visible);
            if manual {
                prop_assert!(got);
            } else if let Some(v) = override_visible {
                prop_assert_eq!(got, v);
            } else if background || source == "bot" {
                prop_assert!(!got);
            } else {
                prop_assert!(got);
            }
        }
    }
}
