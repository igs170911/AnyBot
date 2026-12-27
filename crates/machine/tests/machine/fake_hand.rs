//! A host in front of a hand that does not follow the rules: what it may not ask is refused, what it sends broken is
//! not taken, and a line that breaks half way is said (FR-mach-8, FR-mach-14, FR-mach-23, FR-set-27).

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::{
    Caps, Hub, Identity, LIVE_BROWSER, Link, Msg, Timing, UpdateFile, UpdateSource, video_frame,
};
use anybot_store::hash_text;
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use anybot_tools::{BoxFuture, Machines, PermitCheck, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::support::caps;

/// A host, and the machine `nas` it knows by the key `k`.
struct Rig {
    s: Setup,
    hub: Hub,
    id: i64,
}

async fn rig(name: &str, check: Arc<dyn PermitCheck>) -> Rig {
    let s = setup(&format!("machine-{name}"), 0).await;
    let hub = Hub::new(s.db.clone(), check, Timing::default());
    let id =
        s.db.add_machine(
            "nas".into(),
            hash_text("k"),
            "f".into(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    Rig { s, hub, id }
}

impl Rig {
    /// Open a line to the host without saying anything yet.
    fn line(&self) -> Link {
        let (host, hand) = Link::pair();
        let hub = self.hub.clone();
        let ident = Identity {
            root_pem: "root".into(),
            name: "main".into(),
        };
        tokio::spawn(async move { hub.serve(host, ident).await });
        hand
    }

    /// The hand says hello and is taken in.
    async fn hand(&self, caps: Caps) -> Link {
        let mut hand = self.line();
        let key = "k".to_owned();
        assert!(hand.send(&Msg::Hello { key, caps }).await);
        assert!(matches!(heard(&mut hand).await, Msg::Ready { .. }));
        for _ in 0..200 {
            if self.hub.is_online(self.id) {
                return hand;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the hand never came online");
    }

    /// Run `tool` on the hand, in the background.
    fn call(&self, tool: &'static str, args: Value) -> tokio::task::JoinHandle<ToolOutput> {
        let (ctx, stop): (ToolContext, _) = self.s.ctx("c1");
        let (hub, id) = (self.hub.clone(), self.id);
        tokio::spawn(async move {
            let _stop = stop;
            let elsewhere: Arc<dyn Machines> = Arc::new(hub);
            elsewhere.run(id, tool, args, ctx).await
        })
    }
}

/// The next message that is not a beat or the list of Bots.
async fn heard(hand: &mut Link) -> Msg {
    loop {
        let text = tokio::time::timeout(Duration::from_secs(5), hand.rx.recv())
            .await
            .unwrap()
            .unwrap();
        match Msg::parse(&text).unwrap() {
            Msg::Beat | Msg::Bots { .. } | Msg::TurnEnded { .. } => {}
            m => return m,
        }
    }
}

async fn call_id(hand: &mut Link) -> String {
    match heard(hand).await {
        Msg::Call { id, .. } => id,
        m => panic!("expected a call: {m:?}"),
    }
}

async fn asked(hand: &mut Link, id: &str, what: &str, body: Value) -> Value {
    let msg = Msg::Ask {
        id: id.to_owned(),
        req: 5,
        what: what.to_owned(),
        body,
    };
    assert!(hand.send(&msg).await);
    match heard(hand).await {
        Msg::Answer { req: 5, body } => body,
        m => panic!("expected an answer: {m:?}"),
    }
}

// FR-mach-23: a hand running a command may not reach for the secrets, the gate or the words of a browser
#[tokio::test]
async fn a_hand_may_not_ask_what_its_call_does_not_need() {
    let r = rig("odd-asks", Arc::new(AcceptAll)).await;
    let mut hand = r.hand(caps()).await;
    let run = r.call("shell", json!({ "command": "true" }));
    let id = call_id(&mut hand).await;
    for (what, body, why) in [
        ("everything", json!({}), "主機不認得這種問題"),
        ("check", json!({ "text": "hi" }), "這個問題不能由手腳來問"),
        (
            "secret_info",
            json!({ "secret": 1 }),
            "這個問題不能由手腳來問",
        ),
        ("reveal", json!({ "secret": 1 }), "這個問題不能由手腳來問"),
    ] {
        let a = asked(&mut hand, &id, what, body).await;
        assert_eq!(a, json!({ "error": why }), "{what}");
    }
    let gate = json!({ "tool": "shell", "args": { "command": "rm -rf ~" } });
    let a = asked(&mut hand, &id, "gate", gate).await;
    assert_eq!(a["allow"], json!(false));
    // what is no message, or no part of an answer, does not disturb the call
    hand.tx.send("not a message".into()).await.unwrap();
    let odd = Msg::Rechecked {
        id: id.clone(),
        caps: caps(),
    };
    assert!(hand.send(&odd).await);
    let text = "done".to_owned();
    assert!(
        hand.send(&Msg::Chunk {
            id: id.clone(),
            seq: 0,
            text
        })
        .await
    );
    let done = Msg::Done {
        id,
        chunks: 1,
        is_error: false,
        detail: None,
    };
    assert!(hand.send(&done).await);
    assert_eq!(run.await.unwrap(), ToolOutput::ok("done"));
}

// FR-mach-14
#[tokio::test]
async fn a_line_that_breaks_during_a_call_is_said_and_so_is_a_broken_file() {
    let r = rig("odd-lost", Arc::new(AcceptAll)).await;
    let mut hand = r.hand(caps()).await;
    let run = r.call("send_file", json!({ "path": "a" }));
    let id = call_id(&mut hand).await;
    let blob = Msg::Blob {
        id,
        seq: 0,
        data: "%%%".into(),
        last: true,
    };
    assert!(hand.send(&blob).await);
    let out = run.await.unwrap();
    assert!(
        out.is_error && out.text.starts_with("檔案沒有傳到主機"),
        "{}",
        out.text
    );

    let run = r.call("shell", json!({ "command": "true" }));
    call_id(&mut hand).await;
    let again = r.hub.clone();
    let id = r.id;
    let check = tokio::spawn(async move { again.recheck(id).await });
    assert!(matches!(heard(&mut hand).await, Msg::Recheck { .. }));
    drop(hand);
    let out = run.await.unwrap();
    assert!(
        out.is_error && out.text.contains("nas 在執行途中斷線了"),
        "{}",
        out.text
    );
    assert!(check.await.unwrap().unwrap_err().contains("斷線了"));
}

/// Refuses every permit.
struct Nothing;
impl PermitCheck for Nothing {
    fn verify(&self, _: &str, _: &Value, _: &ToolContext) -> Result<(), String> {
        Err("expired".into())
    }
}

// FR-mach-8
#[tokio::test]
async fn a_call_without_a_good_permit_never_leaves_the_host() {
    let r = rig("odd-permit", Arc::new(Nothing)).await;
    let mut hand = r.hand(caps()).await;
    let out = r.call("shell", json!({ "command": "true" })).await.unwrap();
    assert!(
        out.is_error && out.text.contains("許可憑證不對（expired）"),
        "{}",
        out.text
    );
    assert!(r.hub.send_to(r.id, Msg::Removed).await);
    assert_eq!(heard(&mut hand).await, Msg::Removed, "nothing before it");
}

// FR-mach-6
#[tokio::test]
async fn the_newest_line_of_a_machine_is_the_one_that_counts() {
    let r = rig("odd-twice", Arc::new(AcceptAll)).await;
    assert_eq!(r.hub.name_of(r.id), None);
    assert!(!r.hub.send_to(r.id, Msg::Beat).await);
    let mut old = r.hand(caps()).await;
    assert_eq!(r.hub.name_of(r.id).as_deref(), Some("nas"));
    let watch = r.hub.watch(r.id).await.unwrap();
    assert!(r.hub.watching_current(r.id, &watch));
    assert!(matches!(heard(&mut old).await, Msg::Watch { on: true, .. }));
    let mut new = r.hand(caps()).await;
    assert_eq!(heard(&mut old).await, Msg::Removed);
    assert!(
        !r.hub.watching_current(r.id, &watch),
        "that was the old line"
    );
    let run = r.call("shell", json!({ "command": "true" }));
    call_id(&mut new).await;
    drop(new);
    assert!(run.await.unwrap().is_error);
    // one that says nothing it should is let go
    let mut odd = r.line();
    assert!(odd.send(&Msg::Beat).await);
    assert!(odd.rx.recv().await.is_none());
}

// FR-mach-4
#[tokio::test]
async fn machines_without_a_name_get_one_each() {
    let r = rig("odd-names", Arc::new(AcceptAll)).await;
    for want in ["machine", "machine 2"] {
        r.s.db.open_pair_code("123456").await.unwrap();
        let mut hand = r.line();
        let pair = Msg::Pair {
            code: "123456".into(),
            name: "  ".into(),
            caps: caps(),
        };
        assert!(hand.send(&pair).await);
        let Msg::Paired { machine_id, .. } = heard(&mut hand).await else {
            panic!("not paired");
        };
        let m = r.s.db.get_machine(machine_id).await.unwrap().unwrap();
        assert_eq!(m.name, want);
    }
}

// FR-scr-14: a page too slow for the video gets a fresh start, not a picture that cannot be played
#[tokio::test]
async fn a_page_that_misses_pictures_makes_the_hand_start_over() {
    let r = rig("odd-slow", Arc::new(AcceptAll)).await;
    let mut hand = r.hand(caps()).await;
    let mut page = r.hub.watch(r.id).await.unwrap();
    let mut tab = r.hub.watch_tab(r.id, 7).await.unwrap();
    for _ in 0..2 {
        assert!(matches!(
            heard(&mut hand).await,
            Msg::Watch { on: true, .. }
        ));
    }
    for n in 0..40 {
        hand.media_tx.send(video_frame(n == 0, &[n])).await.unwrap();
    }
    let stream = |id: &str, data: String| Msg::Stream {
        id: id.to_owned(),
        kind: LIVE_BROWSER.to_owned(),
        data,
    };
    assert!(hand.send(&stream("live:none", "nobody's".into())).await);
    for n in 0..8 {
        assert!(hand.send(&stream("live:7", format!("e{n}"))).await);
    }
    // a call that comes back tells that all of it was taken in
    let run = r.call("shell", json!({ "command": "true" }));
    let id = call_id(&mut hand).await;
    let done = Msg::Done {
        id,
        chunks: 0,
        is_error: false,
        detail: None,
    };
    assert!(hand.send(&done).await);
    run.await.unwrap();
    while hand.media_tx.capacity() < hand.media_tx.max_capacity() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let first = page.next_media().await.unwrap();
    assert!(first[2] > 0, "the oldest pictures are gone");
    assert!(matches!(
        heard(&mut hand).await,
        Msg::Watch {
            on: true,
            thread: None
        }
    ));
    assert_eq!(tab.next().await.as_deref(), Some("e4"));
}

// INV-live-2: whoever watches a hand hears that its line is gone, and can start again on the next one
#[tokio::test]
async fn watching_a_hand_ends_with_its_line() {
    let r = rig("odd-watch-end", Arc::new(AcceptAll)).await;
    let hand = r.hand(caps()).await;
    let mut page = r.hub.watch(r.id).await.unwrap();
    let mut tab = r.hub.watch_tab(r.id, 7).await.unwrap();
    drop(hand);
    let ended = tokio::time::timeout(Duration::from_secs(5), async {
        (
            page.next_media().await.is_none(),
            tab.next().await.is_none(),
        )
    });
    assert_eq!(ended.await, Ok((true, true)));
    assert!(!r.hub.is_online(r.id));
    let _new = r.hand(caps()).await;
    assert!(r.hub.watch(r.id).await.is_ok());
}

/// Has no program, or one that is not there.
struct Broken(bool);
impl UpdateSource for Broken {
    fn program_for<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> BoxFuture<'a, Result<UpdateFile, String>> {
        Box::pin(async {
            if self.0 {
                return Err("no program for this system".into());
            }
            Ok(UpdateFile {
                list: "LIST".into(),
                sig: "SIG".into(),
                path: "/nonexistent/anybot".into(),
                size: 9,
            })
        })
    }
}

// FR-set-27: a hand that cannot be updated goes on as it was
#[tokio::test]
async fn an_update_that_cannot_be_sent_leaves_the_hand_working() {
    let r = rig("odd-update", Arc::new(AcceptAll)).await;
    let mine = Caps {
        updates: true,
        ..caps()
    };
    // nobody can give the program: asked for, and still taken in
    r.hub.want_update(&[r.id]);
    drop(r.hand(mine.clone()).await);
    assert!(r.hub.update_wanted(r.id), "kept for when there is one");
    r.hub.set_update_source(Arc::new(Broken(true)));
    drop(r.hand(mine.clone()).await);
    assert!(!r.hub.update_wanted(r.id), "one try for each asking");
    // the program is gone from the disk: the line ends, and the next hello is taken in
    r.hub.set_update_source(Arc::new(Broken(false)));
    r.hub.want_update(&[r.id]);
    let mut hand = r.line();
    let hello = Msg::Hello {
        key: "k".into(),
        caps: mine.clone(),
    };
    assert!(hand.send(&hello).await);
    assert!(matches!(
        heard(&mut hand).await,
        Msg::Update { size: 9, .. }
    ));
    assert!(hand.rx.recv().await.is_none());
    r.hand(mine).await;
}
