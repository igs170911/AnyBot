//! Tests of what /goal and /plan do to the goal the notes already hold: a new goal takes the old one's place,
//! giving one up ends it, a plan that is given up leaves the goal, and an approved plan leaves only its own.

use std::time::Duration;

use anybot_provider::{Request, Role};
use serde_json::json;

use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, all_text, is_verify, results_in};

/// A model that thinks for ever: the turn stays where it began until the test stops it.
fn thinking(_: &Request) -> Reply {
    Reply {
        hang: true,
        ..Reply::default()
    }
}

/// The notes as the engine left them, the newest last.
async fn notes(l: &L) -> Vec<String> {
    l.bodies("work.notes")
        .await
        .iter()
        .map(|b| b["text"].as_str().unwrap().to_owned())
        .collect()
}

/// Say `text`, let its turn begin (the model was asked) and stop it.
async fn say_and_stop(l: &L, id: &str, text: &str) {
    let (asked, ended) = (l.gw.steps().len(), l.bodies("turn.ended").await.len());
    l.say(id, text).await;
    for _ in 0..400 {
        if l.gw.steps().len() > asked {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    l.agent.stop(l.thread);
    l.wait("turn.ended", ended + 1).await;
    l.idle().await;
}

async fn write_notes(l: &L, text: &str) {
    let e = ev(l.thread, None, "work.notes", &json!({ "text": text }));
    l.db.append(e).await.unwrap();
}

#[tokio::test]
async fn a_new_goal_takes_the_place_of_the_open_one_and_the_same_goal_keeps_its_notes() {
    let l = lp("goal-replace", vec![], None, thinking).await;
    say_and_stop(&l, "c1", "/goal 官網改版").await;
    assert_eq!(notes(&l).await, ["- [ ] 目標：官網改版"]);
    let with_steps = "- [ ] 目標：官網改版\n- [ ] 驗收：首頁有新標題\n- [x] 看首頁";
    write_notes(&l, with_steps).await;
    say_and_stop(&l, "c2", "/goal  官網改版 ").await;
    assert_eq!(notes(&l).await.last().unwrap(), with_steps, "it goes on");
    say_and_stop(&l, "c3", "/goal 寫一份週報").await;
    assert_eq!(notes(&l).await.last().unwrap(), "- [ ] 目標：寫一份週報");
}

#[tokio::test]
async fn a_goal_of_several_lines_is_kept_whole() {
    let l = lp("goal-lines", vec![], None, thinking).await;
    say_and_stop(&l, "c1", "/goal 兩件事都做完：\n1. 首頁\n2. 週報").await;
    assert_eq!(
        notes(&l).await,
        ["- [ ] 目標：兩件事都做完： 1. 首頁 2. 週報"]
    );
}

// a goal that passed before and is asked for again is checked again
#[tokio::test]
async fn a_passed_goal_asked_for_again_is_open_and_checked_again() {
    let rule = |r: &Request| {
        if is_verify(r) {
            return Reply::text(r#"{"passed": true, "gaps": [], "blocking": ""}"#);
        }
        if results_in(r).is_multiple_of(2) {
            let done = json!({ "notes": "- [x] 目標：官網改版" });
            Reply::calls(&[("n1", "work_notes", done)])
        } else {
            Reply::text("改好了。")
        }
    };
    let tools = anybot_tools::builtin_tools()
        .into_iter()
        .filter(|t| t.name() == "work_notes")
        .collect();
    let l = lp("goal-again", tools, None, rule).await;
    l.say("c1", "/goal 官網改版").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.bodies("goal.verdict").await.len(), 1);
    l.idle().await;
    l.say("c2", "/goal 官網改版").await;
    l.wait("turn.ended", 2).await;
    assert_eq!(l.bodies("goal.verdict").await.len(), 2, "checked again");
}

#[tokio::test]
async fn giving_the_goal_up_ends_it_and_the_model_is_told() {
    for (i, text) in ["放棄目標", "/goal clear", "/goal 取消"].iter().enumerate() {
        let l = lp(&format!("goal-drop-{i}"), vec![], None, thinking).await;
        say_and_stop(&l, "c1", "/goal 官網改版").await;
        say_and_stop(&l, "c2", text).await;
        assert_eq!(notes(&l).await.last().unwrap(), "", "{text}");
        let asked = all_text(l.gw.steps().last().unwrap(), Role::User);
        assert!(asked.contains("【已放棄目標】"), "{asked}");
    }
}

// a model that only talks does not end the turn while its /goal is open
#[tokio::test]
async fn a_goal_goes_on_when_the_model_only_says_it_will_do_it() {
    let rule = |r: &Request| {
        if all_text(r, Role::User).contains("【繼續】") {
            Reply {
                hang: true,
                ..Reply::default()
            }
        } else {
            Reply::text("好，我會把官網改版。")
        }
    };
    let l = lp("goal-talk", vec![], None, rule).await;
    write_notes(&l, "- [ ] 目標：官網改版\n- [ ] 改首頁").await;
    l.say("c1", "/goal 官網改版").await;
    l.wait("loop.hint", 1).await;
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
}

#[tokio::test]
async fn giving_a_plan_up_leaves_the_goal_that_was_open_before_it() {
    let goal = "- [ ] 目標：官網改版\n- [ ] 改首頁";
    let l = lp("plan-drop", vec![], None, thinking).await;
    write_notes(&l, goal).await;
    write_notes(&l, &format!("{goal}\n- [ ] 計畫目標：寫週報")).await;
    say_and_stop(&l, "c1", "放棄計畫").await;
    assert_eq!(notes(&l).await.last().unwrap(), goal);
    // with nothing open before it, the notes are empty; a goal given up earlier does not come back
    say_and_stop(&l, "c2", "放棄目標").await;
    write_notes(&l, "- [ ] 計畫目標：寫週報").await;
    say_and_stop(&l, "c3", "放棄計畫").await;
    assert_eq!(notes(&l).await.last().unwrap(), "");
}

#[tokio::test]
async fn an_approved_plan_leaves_only_its_own_goal_and_criteria() {
    let old = "- [x] 目標：官網改版（已驗收）\n- [x] 驗收：首頁有新標題";
    let l = lp("plan-over-goal", vec![], None, thinking).await;
    write_notes(&l, old).await;
    let plan = "- [ ] 計畫目標：寫週報\n- [ ] 驗收：週報檔案存在\n- [ ] 收集資料";
    write_notes(&l, &format!("{old}\n{plan}")).await;
    say_and_stop(&l, "c1", "照這個計畫做").await;
    assert_eq!(
        notes(&l).await.last().unwrap(),
        "- [ ] 目標：寫週報\n- [ ] 驗收：週報檔案存在\n- [ ] 收集資料"
    );
}
