//! Unit tests for `step`.
use crate::engine::By;
use crate::engine::tests::{bot, card, graph};
use crate::error::Error;
use crate::graph::Kind;
use crate::test_support::{settled, setup};

fn output(id: u64, bot: Option<i64>, save: bool) -> crate::graph::Node {
    card(
        id,
        Kind::Output {
            bot,
            notify: true,
            save,
            text: "好了：{結果}".into(),
        },
    )
}

// FR-wf-9, FR-wf-3
#[tokio::test]
async fn words_and_files_go_on_and_an_output_fills_in_the_result() {
    let g = graph(
        vec![
            card(
                2,
                Kind::Prompt {
                    text: "三則新聞\n細節".into(),
                },
            ),
            card(
                3,
                Kind::Material {
                    files: vec!["m1".into()],
                },
            ),
            bot(4, 10),
            output(5, Some(20), true),
        ],
        &[(1, 2, None), (2, 3, None), (3, 4, None), (4, 5, None)],
    );
    let (db, flows, fake, flow) = setup("step-output", &g).await;
    fake.with(|s| s.answers.insert(10, "整理好了\n第二行".into()));
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    assert_eq!(settled(&db, run).await.state, "done");
    let ask = fake.with(|s| s.asks[0].clone());
    assert!(
        ask.text.contains("三則新聞") && ask.files == ["m1"],
        "{ask:?}"
    );
    let out = fake.with(|s| s.outputs[0].clone());
    assert_eq!(
        (out.text.as_str(), out.bot, out.save_as, out.notify),
        ("好了：整理好了", Some(20), Some(20), true)
    );
    assert_eq!(
        out.result, "好了：整理好了\n第二行",
        "chat and file: whole result"
    );
    assert_eq!(out.files, ["file-10"]);
}

// FR-wf-9
#[tokio::test]
async fn a_saved_output_belongs_to_the_last_bot_or_fails_without_one() {
    let g = graph(
        vec![bot(2, 10), output(3, None, true)],
        &[(1, 2, None), (2, 3, None)],
    );
    let (db, flows, fake, flow) = setup("step-owner", &g).await;
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    settled(&db, run).await;
    assert_eq!(fake.with(|s| s.outputs[0].save_as), Some(10));
    let g = graph(vec![output(2, None, true)], &[(1, 2, None)]);
    db.save_flow(flow, "w", &serde_json::to_string(&g).unwrap())
        .await
        .unwrap();
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    let r = settled(&db, run).await;
    assert!(
        r.state == "failed" && r.why.contains("flow_output_no_owner"),
        "{r:?}"
    );
}

// FR-wf-6
#[tokio::test]
async fn a_model_card_answers_without_a_bot() {
    let m = card(
        2,
        Kind::Model {
            provider_id: 1,
            model: "m".into(),
            system: "s".into(),
            prompt: "翻譯".into(),
        },
    );
    let g = graph(vec![m, bot(3, 10)], &[(1, 2, None), (2, 3, None)]);
    let (db, flows, fake, flow) = setup("step-model", &g).await;
    fake.with(|s| s.models.insert("m".into(), "translated".into()));
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    settled(&db, run).await;
    assert_eq!(db.flow_steps(run).await.unwrap()[1].output, "translated");
    assert_eq!(
        fake.with(|s| s.asks.len()),
        1,
        "only the Bot card asked a Bot"
    );
}

// FR-wf-10
#[tokio::test]
async fn a_card_tried_on_its_own_uses_the_last_result_and_is_not_a_run() {
    let g = graph(vec![bot(2, 10), bot(3, 11)], &[(1, 2, None), (2, 3, None)]);
    let (db, flows, fake, flow) = setup("step-try", &g).await;
    let run = flows.run(flow, By::Manual, "").await.unwrap();
    settled(&db, run).await;
    fake.with(|s| s.answers.insert(11, "tried".into()));
    let (out, thread) = flows.try_card(flow, 3).await.unwrap();
    assert_eq!((out.as_str(), thread), ("tried", Some(1002)));
    assert!(fake.with(|s| s.asks[2].text.contains("answer from 10")));
    assert_eq!(
        db.flow_runs(flow, None, 10).await.unwrap().len(),
        1,
        "not counted as a run"
    );
    assert!(matches!(
        flows.try_card(flow, 1).await,
        Err(Error::CannotTry)
    ));
}
