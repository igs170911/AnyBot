//! Old Bots and model services in the new version's terms (wiki 22: 「每一種舊資料怎麼處理」).

use std::path::Path;

use crate::model::{OldBot, OldProvider, Secret};
use crate::seal::LOCKED;
use crate::state::{Bot, State};

/// How many fallbacks the new version keeps.
const FALLBACKS: usize = 3;

/// The `providers` key of the old enum name a Bot names (`OpenCodeGo` → `opencode-go`).
pub fn provider_key(kind: &str) -> String {
    match kind {
        "OpenAi" => "openai".into(),
        "ChatGpt" => "chatgpt".into(),
        "ClaudeCode" => "claude-code".into(),
        "OpenRouter" => "openrouter".into(),
        "OpenCodeGo" => "opencode-go".into(),
        other => other.to_lowercase(),
    }
}

/// Old 思考模式 → the new thinking level.
pub fn thinking(old: &str) -> String {
    match old {
        "low" => "fast",
        "medium" => "balanced",
        "high" => "deep",
        _ => "auto",
    }
    .into()
}

/// soul first, then the instructions (the old version folded them the same way).
fn fold_soul(soul: &str, instructions: &str) -> String {
    match (soul.trim(), instructions.trim()) {
        ("", i) => i.to_owned(),
        (s, "") => s.to_owned(),
        (s, i) if i.contains(s) => i.to_owned(),
        (s, i) => format!("{s}\n\n{i}"),
    }
}

fn has(list: Option<&Vec<String>>, key: &str) -> bool {
    list.is_none_or(|l| l.iter().any(|x| x == key))
}

/// One old Bot, with its conversations from `folder`.
pub fn bot(folder: &Path, b: &Bot) -> OldBot {
    OldBot {
        id: b.id,
        name: b.name.trim().to_owned(),
        description: b.description.clone(),
        instructions: fold_soul(&b.soul, &b.instructions),
        strengths: b.strengths.trim().to_owned(),
        not_for: b.not_for.trim().to_owned(),
        shape: b.shape.clone(),
        color: b.color.clone(),
        model: (provider_key(&b.provider), b.model.clone()),
        fallbacks: b
            .fallbacks
            .iter()
            .take(FALLBACKS)
            .map(|f| (provider_key(&f.provider), f.model.clone()))
            .collect(),
        thinking: thinking(&b.thinking),
        tools_files: b.tools_enabled && has(b.abilities.as_ref(), "files"),
        tools_browser: has(b.abilities.as_ref(), "browser"),
        skills: b.skills.clone(),
        allow_rules: b.allow_rules.clone(),
        group: !b.members.is_empty(),
        threads: crate::chats::threads_of(folder, b),
    }
}

/// The services worth bringing: every one with a key, and every one a Bot uses.
pub fn providers(state: &State) -> Vec<OldProvider> {
    let mut keys: Vec<String> = state
        .providers
        .iter()
        .filter(|(_, p)| !p.api_key.is_empty())
        .map(|(k, _)| k.clone())
        .collect();
    for b in &state.bots {
        let used = std::iter::once(&b.provider).chain(b.fallbacks.iter().map(|f| &f.provider));
        for kind in used.filter(|k| !k.is_empty()) {
            let k = provider_key(kind);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    keys.into_iter()
        .map(|key| {
            let p = state.providers.get(&key);
            let raw = p.map(|p| p.api_key.as_str()).unwrap_or_default();
            OldProvider {
                base_url: p.map(|p| p.base_url.clone()).unwrap_or_default(),
                default_model: p.map(|p| p.default_model.clone()).unwrap_or_default(),
                api_key: (!raw.is_empty() && raw != LOCKED).then(|| Secret::new(raw.to_owned())),
                key_locked: raw == LOCKED,
                key,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_names_become_keys() {
        assert_eq!(provider_key("Xai"), "xai");
        assert_eq!(provider_key("OpenCodeGo"), "opencode-go");
        assert_eq!(provider_key("ClaudeCode"), "claude-code");
        assert_eq!(provider_key("Custom"), "custom");
    }

    // FR-mig-10: the old soul is folded into the instructions
    #[test]
    fn soul_goes_first_in_the_instructions() {
        assert_eq!(
            fold_soul("Be kind.", "Answer short."),
            "Be kind.\n\nAnswer short."
        );
        assert_eq!(fold_soul("", "x"), "x");
        assert_eq!(fold_soul("same", "same here"), "same here");
    }

    #[test]
    fn thinking_levels_map_over() {
        assert_eq!(thinking(""), "auto");
        assert_eq!(thinking("high"), "deep");
    }

    #[test]
    fn abilities_none_means_all() {
        let mut b = Bot {
            tools_enabled: true,
            ..Bot::default()
        };
        let o = bot(Path::new("/nonexistent"), &b);
        assert!(o.tools_files && o.tools_browser);
        b.abilities = Some(vec!["web".into()]);
        let o = bot(Path::new("/nonexistent"), &b);
        assert!(!o.tools_files && !o.tools_browser);
    }
}
