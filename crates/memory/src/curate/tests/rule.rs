//! A rule found in a conversation becomes a candidate, never a note (FR-rule-15 to 17).

use super::{Rig, rig};
use crate::words;

const RULE: &str = r#"[{"op":"rule","when":"emoji","value":"*","do":"fix","why":"他不要 emoji","example":"好的 😀","explicit":false}]"#;

async fn candidates(r: &Rig) -> Vec<anybot_store::GateRule> {
    r.s.db
        .gate_all_rules(r.s.bot)
        .await
        .unwrap()
        .into_iter()
        .filter(|g| g.action == "emoji")
        .collect()
}

// FR-rule-15, FR-rule-16
#[tokio::test]
async fn an_always_or_never_is_a_candidate_rule_and_not_a_note() {
    let r = rig("rule-cand").await;
    r.chat("回答不要用 emoji", "好的 😀").await;
    r.model.says(&[RULE]);
    // nothing for the chat to show yet: it is only the first time
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 0);
    let c = candidates(&r).await;
    assert_eq!((c.len(), c[0].hook.status.as_str()), (1, "candidate"));
    assert_eq!(
        c[0].hook.cases,
        ["好的 😀"],
        "the wrong answer is its first case"
    );
    assert!(r.note("emoji").await.is_none());
    assert!(r.s.bodies("memory.noted").await.is_empty());
}

// FR-rule-16, FR-rule-17
#[tokio::test]
async fn the_same_root_again_is_the_same_candidate_and_the_third_asks() {
    let r = rig("rule-three").await;
    for (n, example) in ["a 😀", "b 😀", "c 😀"].iter().enumerate() {
        r.chat(&format!("又用了 emoji {n}"), example).await;
        let said = RULE.replace("好的 😀", example);
        r.model.says(&[said.as_str()]);
        let shown = r.cur.curate_thread(r.s.thread).await.unwrap();
        assert_eq!(shown, usize::from(n == 2), "only the third example asks");
    }
    let c = candidates(&r).await;
    assert_eq!(c.len(), 1, "one rule, three cases");
    assert_eq!(c[0].hook.cases.len(), 3);
    let item = r.s.bodies("memory.noted").await.pop().unwrap()["items"][0].clone();
    assert_eq!(
        (item["action"].as_str(), item["note_id"].as_i64()),
        (Some("rule"), Some(c[0].id))
    );
    assert_eq!(item["text"], "他不要 emoji");
    // a rule that is not in force does not run
    assert!(
        r.s.db
            .gate_text_rules(r.s.bot)
            .await
            .unwrap()
            .iter()
            .all(|t| t.action != "emoji")
    );
}

// FR-rule-17
#[tokio::test]
async fn a_rule_said_outright_asks_at_once() {
    let r = rig("rule-explicit").await;
    r.chat("以後一律不要用 emoji", "好的 😀").await;
    let said = RULE.replace(r#""explicit":false"#, r#""explicit":true"#);
    r.model.says(&[said.as_str()]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);
}

// FR-rule-16
#[tokio::test]
async fn a_rule_turned_down_is_not_asked_again_but_counted() {
    let r = rig("rule-no").await;
    r.chat("不要 emoji", "a 😀").await;
    let said = RULE.replace(r#""explicit":false"#, r#""explicit":true"#);
    r.model.says(&[said.as_str()]);
    r.cur.curate_thread(r.s.thread).await.unwrap();
    let id = candidates(&r).await[0].id;
    r.s.db.gate_dismiss_rule(id).await.unwrap();
    r.chat("又 emoji 了", "b 😀").await;
    let again = said.replace("好的 😀", "b 😀");
    r.model.says(&[again.as_str()]);
    assert_eq!(
        r.cur.curate_thread(r.s.thread).await.unwrap(),
        0,
        "nothing shown"
    );
    let c = candidates(&r).await;
    assert_eq!(
        (c[0].hits, c[0].hook.cases.len()),
        (1, 2),
        "the sighting still counts"
    );
}

// M4-29.3, FR-rule-15: each kind of thing has one home; how a job is done goes to the skills
#[test]
fn the_tidying_sends_ways_of_doing_to_the_skills_and_always_or_never_to_the_rules() {
    let p = words::CURATE_SYSTEM;
    assert!(p.contains(r#"{"op":"rule""#));
    assert!(p.contains("存成技能") && p.contains("使用者糾正的步驟"));
    assert!(p.contains("權限閘"));
}
