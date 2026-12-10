//! The fixed text every Bot reads every turn (the system prompt and the tool
//! list) stays under a measured budget in `scripts/prompt-budget.json`, which
//! may only go down (`scripts/check-prompt-budget.mjs`).

use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;

/// The budget file, read at build time so a raised number shows in the diff.
const BUDGET: &str = include_str!("../../../../scripts/prompt-budget.json");

fn budget(key: &str) -> u64 {
    let v: serde_json::Value = serde_json::from_str(BUDGET).unwrap();
    v[key].as_u64().unwrap()
}

#[tokio::test]
async fn the_fixed_prompt_of_a_new_bot_stays_under_its_budget() {
    let l = lp("prompt-budget", vec![], None, |_| Reply::text("ok")).await;
    let info = l.agent.context_info(l.thread).await.unwrap();
    let limit = budget("agent_fixed_tokens");
    // measured with the project's own estimate (the 「對話長度」 bar), on an
    // empty conversation: only what every turn carries
    println!(
        "fixed prompt of a new Bot: {} tokens (budget {limit})",
        info.tokens
    );
    assert!(
        info.tokens <= limit,
        "the fixed prompt is {} tokens, over the budget of {limit} in scripts/prompt-budget.json: \
         shorten the prompt text instead; the budget only goes down",
        info.tokens
    );
}
