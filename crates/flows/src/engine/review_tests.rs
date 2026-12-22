//! The "write, review against the same files, approve, post, remember" workflow
//! of an account with a persona, a memory and rules: what each card is handed.

use super::tests::{bot, card, graph};
use super::*;
use crate::graph::{Judge, Kind, Port};
use crate::hands::BotAsk;
use crate::test_support::{Fake, finished, settled, setup};

const WRITER: i64 = 10;
const REVIEWER: i64 = 20;
const POSTER: i64 = 30;
const REMEMBER: i64 = 40;
const FILES: [&str; 3] = ["persona", "memory", "rules"];

/// 1 trigger → 2 material(3 files) → 3 writer; 2 → 4 check(reviewer Bot) (unless `direct` is
/// false); 3 → 4; 4 yes → 5 approve → 6 poster → 7 memory → 8 output; 4 no → 9 output (notify).
fn review_graph(direct: bool) -> Graph {
    let material = card(
        2,
        Kind::Material {
            files: FILES.iter().map(|s| (*s).to_owned()).collect(),
        },
    );
    let check = card(
        4,
        Kind::Check {
            judge: Judge::Bot { bot: REVIEWER },
            condition: "follows the rules".into(),
        },
    );
    let approve = card(
        5,
        Kind::Approve {
            prompt: "post it?".into(),
        },
    );
    let out = |id, text: &str| {
        card(
            id,
            Kind::Output {
                bot: None,
                notify: true,
                save: false,
                text: text.into(),
            },
        )
    };
    let mut lines = vec![
        (1, 2, None),
        (2, 3, None),
        (3, 4, None),
        (4, 5, Some(Port::Yes)),
        (4, 9, Some(Port::No)),
        (5, 6, None),
        (6, 7, None),
        (7, 8, None),
    ];
    if direct {
        lines.push((2, 4, None));
    }
    graph(
        vec![
            material,
            bot(3, WRITER),
            check,
            approve,
            bot(6, POSTER),
            bot(7, REMEMBER),
            out(8, "posted: {結果}"),
            out(9, "not posted: {結果}"),
        ],
        &lines,
    )
}

fn ask_of(fake: &Fake, who: i64) -> Option<BotAsk> {
    fake.with(|s| s.asks.iter().find(|a| a.bot == who).cloned())
}

async fn start(
    name: &str,
    direct: bool,
    review: &str,
) -> (anybot_store::Db, Flows, Fake, i64, i64) {
    let (db, flows, fake, flow) = setup(name, &review_graph(direct)).await;
    fake.with(|s| {
        s.answers.insert(WRITER, "DRAFT line one\nline two".into());
        s.answers.insert(REVIEWER, review.into());
    });
    let run = flows
        .run(flow, By::Manual, "write today's post")
        .await
        .unwrap();
    (db, flows, fake, flow, run)
}

// FR-wf-5, FR-wf-7
#[tokio::test]
async fn the_writer_and_the_reviewer_both_get_the_three_files_and_the_reviewer_the_draft() {
    let (db, _flows, fake, _f, run) = start("review-files", true, "是").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    let w = ask_of(&fake, WRITER).unwrap();
    assert_eq!(w.files, FILES);
    let r = ask_of(&fake, REVIEWER).unwrap();
    for f in FILES {
        assert!(r.files.contains(&f.to_owned()), "reviewer lacks {f}");
    }
    assert!(r.text.contains("DRAFT line one\nline two"), "{}", r.text);
}

// FR-wf-5
#[tokio::test]
async fn without_the_line_from_the_material_the_reviewer_does_not_get_the_files() {
    let (db, _flows, fake, _f, run) = start("review-no-line", false, "是").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    let r = ask_of(&fake, REVIEWER).unwrap();
    assert!(
        FILES.iter().all(|f| !r.files.contains(&(*f).to_owned())),
        "{:?}",
        r.files
    );
    assert_eq!(r.files, [format!("file-{WRITER}")]);
}

// FR-wf-7, FR-wf-8
#[tokio::test]
async fn a_no_goes_the_no_way_with_its_reason_and_the_post_never_starts() {
    let (db, flows, fake, _f, run) = start("review-no", true, "否：太像廣告").await;
    assert_eq!(settled(&db, run).await.state, "done");
    assert!(ask_of(&fake, POSTER).is_none() && ask_of(&fake, REMEMBER).is_none());
    let outs = fake.with(|s| s.outputs.clone());
    assert_eq!(outs.len(), 1);
    assert!(outs[0].text.starts_with("not posted: "));
    assert!(
        outs[0].result.contains("太像廣告"),
        "the reason is in the result"
    );
    // the notification carries `text`: its first line is now the reason
    assert!(outs[0].text.contains("太像廣告"), "{:?}", outs[0].text);
    assert!(
        outs[0].result.contains("DRAFT line one"),
        "the whole input is still there"
    );
    assert!(flows.go_on(run, None).await.is_err());
}

// FR-wf-7, FR-wf-8, FR-wf-5
#[tokio::test]
async fn a_yes_waits_for_the_person_and_the_post_gets_the_draft_after_it() {
    let (db, flows, fake, _f, run) = start("review-yes", true, "是").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    assert!(ask_of(&fake, POSTER).is_none(), "not before the approval");
    flows.go_on(run, None).await.unwrap();
    assert_eq!(finished(&db, run).await.state, "done");
    let p = ask_of(&fake, POSTER).unwrap();
    assert!(p.text.contains("DRAFT line one\nline two"));
    let m = ask_of(&fake, REMEMBER).unwrap();
    assert!(
        m.text.contains("answer from 30"),
        "the memory step sees what the post said"
    );
    assert_eq!(fake.with(|s| s.outputs.len()), 1);
}

// FR-wf-7
#[tokio::test]
async fn a_yes_with_a_reason_does_not_put_the_reason_into_what_the_post_gets() {
    let (db, flows, fake, _f, run) = start("review-yes-why", true, "是：符合人設").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    flows.go_on(run, None).await.unwrap();
    assert_eq!(finished(&db, run).await.state, "done");
    let p = ask_of(&fake, POSTER).unwrap();
    assert!(
        !p.text.contains("符合人設"),
        "the reason leaks to the poster: {}",
        p.text
    );
    assert!(p.text.contains("DRAFT line one"));
    let steps = db.flow_steps(run).await.unwrap();
    let check = steps.iter().find(|s| s.node == 4).unwrap();
    assert_eq!(check.why, "符合人設", "the reason stays with the step");
}

/// The run waits and its driver is on its way out: still listed, no longer listening.
async fn leaving(flows: &Flows, run: i64) {
    while flows.live().contains_key(&run) {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let live = Live {
        stop: watch::channel(false).0,
        poke: Arc::new(Notify::new()),
    };
    flows.live().insert(run, live);
}

// INV-flow-1, FR-wf-8
#[tokio::test]
async fn a_yes_said_while_the_driver_is_leaving_still_goes_on() {
    let (db, flows, fake, flow, run) = start("review-yes-leaving", true, "是").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    leaving(&flows, run).await;
    flows.go_on(run, None).await.unwrap();
    flows.ended(run, flow).await;
    assert_eq!(finished(&db, run).await.state, "done");
    assert!(ask_of(&fake, POSTER).is_some());
}

// INV-flow-1, FR-wf-16
#[tokio::test]
async fn a_stop_said_while_the_driver_is_leaving_still_stops() {
    let (db, flows, fake, flow, run) = start("review-stop-leaving", true, "是").await;
    assert_eq!(settled(&db, run).await.state, "waiting");
    leaving(&flows, run).await;
    flows.stop(run).await.unwrap();
    flows.ended(run, flow).await;
    assert_eq!(finished(&db, run).await.state, "stopped");
    assert!(ask_of(&fake, POSTER).is_none());
}
