//! Tests of keeping a project, reading what changed and putting it back.

use std::process::Command;

use anybot_store::NewEvent;
use anybot_tools::Curator;

use super::*;

pub(super) struct Rig {
    pub keeper: Keeper,
    db: Db,
    pub thread: i64,
    pub dir: PathBuf,
}

/// The same bytes, saved in another second (git tells no finer times apart).
pub(super) fn saved_at_another_time(path: &std::path::Path) {
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(at).unwrap();
}

/// A conversation in a fresh project folder; `inner` puts the project below a repository.
pub(super) async fn rig(name: &str, inner: &str) -> Rig {
    let base = anybot_store::scratch::path("files-tests", name);
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("code").join(inner);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(base.join("data")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let db = Db::open(&base.join("data")).unwrap();
    let bot = anybot_store::NewBot {
        name: "B".into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name("B"),
        pinned: true,
        sort: None,
        group_id: None,
    };
    let bot = db.create_bot(bot).await.unwrap().id;
    let t = db
        .create_project_thread(bot, dir.display().to_string())
        .await
        .unwrap()
        .unwrap();
    Rig {
        keeper: Keeper::new(db.clone()),
        db,
        thread: t.id,
        dir,
    }
}

impl Rig {
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let p = self.dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, path: &str) -> Option<String> {
        let bytes = std::fs::read(self.dir.join(path)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn event(&self, kind: &str) -> u64 {
        let mut e = NewEvent::new(kind, "user", "{}");
        (e.thread_id, e.turn_id) = (Some(self.thread), Some(1));
        self.db.append(e).await.unwrap()
    }

    /// The person says something and the Bot does `work`; the message's seq.
    pub async fn turn(&self, work: impl FnOnce()) -> u64 {
        let said = self.event("chat.user").await;
        self.keeper.keep(self.thread, "start").await;
        self.event("turn.started").await;
        work();
        self.keeper.keep(self.thread, "end").await;
        said
    }

    pub async fn rewind(&self, seq: u64, also: &[&str]) -> Rewound {
        let also = also.iter().map(|s| (*s).to_owned()).collect();
        self.keeper
            .rewind(self.thread, seq, &also, false)
            .await
            .unwrap()
    }

    fn git(&self, args: &[&str]) {
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap();
        assert!(ok.status.success(), "{ok:?}");
    }
}

fn names(c: &Changes) -> Vec<(&str, &str)> {
    c.files.iter().map(|f| (f.path.as_str(), f.how)).collect()
}

#[tokio::test]
async fn what_a_command_renamed_and_deleted_is_seen_and_put_back() {
    let r = rig("keep-rename", "").await;
    r.write("src/a.rs", "one\ntwo\nthree\nfour\n");
    r.write("src/b.rs", "gone soon\n");
    r.write("windows.txt", "a\r\nb\r\n");
    r.write(".gitattributes", "* text=auto\n");
    let said = r
        .turn(|| {
            std::fs::rename(r.dir.join("src/a.rs"), r.dir.join("src/z.rs")).unwrap();
            std::fs::remove_file(r.dir.join("src/b.rs")).unwrap();
            r.write("windows.txt", "a\nb\n");
            r.write("new/deep.txt", "new\n");
        })
        .await;
    let c = r.keeper.changes(r.thread, Since::Start).await.unwrap();
    assert_eq!(
        names(&c),
        [
            ("new/deep.txt", "added"),
            ("src/b.rs", "deleted"),
            ("src/z.rs", "renamed"),
            ("windows.txt", "changed")
        ]
    );
    assert_eq!(c.files[2].was.as_deref(), Some("src/a.rs"));
    assert_eq!((c.files[0].added, c.files[0].removed), (1, 0));
    assert_eq!(
        c.files[1].patch.as_deref(),
        Some("@@ -1 +0,0 @@\n-gone soon\n")
    );

    let done = r.rewind(said, &[]).await;
    assert!(done.yours.is_empty(), "{done:?}");
    assert_eq!(r.read("src/a.rs").unwrap(), "one\ntwo\nthree\nfour\n");
    assert_eq!(r.read("src/b.rs").unwrap(), "gone soon\n");
    assert_eq!(r.read("windows.txt").unwrap(), "a\r\nb\r\n");
    assert!(!r.dir.join("new").exists() && !r.dir.join("src/z.rs").exists());

    // and back again
    let undone = r.keeper.undo(r.thread, done.event.unwrap()).await.unwrap();
    assert_eq!(undone.files.len(), done.files.len());
    assert_eq!(r.read("new/deep.txt").unwrap(), "new\n");
    assert!(r.read("src/a.rs").is_none());
}

// INV-work-4
#[tokio::test]
async fn a_file_saved_again_as_it_is_does_not_stop_going_back() {
    let r = rig("keep-again", "").await;
    r.write("bot.txt", "0");
    let first = r.turn(|| r.write("bot.txt", "bot")).await;
    saved_at_another_time(&r.dir.join("bot.txt"));
    let done = r.rewind(first, &[]).await;
    assert_eq!(done.files, ["bot.txt"]);
    assert_eq!(r.read("bot.txt").unwrap(), "0");
}

// INV-work-4
#[tokio::test]
async fn what_the_person_changed_stays_unless_they_say_so() {
    let r = rig("keep-yours", "").await;
    r.write("bot.txt", "0");
    r.write("both.txt", "0");
    r.write("mine.txt", "0");
    let first = r
        .turn(|| {
            r.write("bot.txt", "bot");
            r.write("both.txt", "bot");
        })
        .await;
    r.write("both.txt", "bot, then me");
    r.write("mine.txt", "me");
    r.turn(|| r.write("bot.txt", "bot again")).await;
    r.write("after.txt", "me, later");

    let none = BTreeSet::new();
    let plan = r.keeper.rewind(r.thread, first, &none, true).await.unwrap();
    assert_eq!(plan.files, ["bot.txt"]);
    assert_eq!(plan.yours, ["after.txt", "both.txt", "mine.txt"]);
    assert_eq!(
        r.read("bot.txt").unwrap(),
        "bot again",
        "asking does nothing"
    );

    let done = r.rewind(first, &["both.txt"]).await;
    assert_eq!(done.files, ["bot.txt", "both.txt"]);
    assert_eq!(r.read("bot.txt").unwrap(), "0");
    assert_eq!(r.read("both.txt").unwrap(), "0");
    assert_eq!(r.read("mine.txt").unwrap(), "me");
    assert_eq!(r.read("after.txt").unwrap(), "me, later");

    // what is left to put back is only what was the person's
    let again = r.keeper.rewind(r.thread, first, &none, true).await.unwrap();
    assert!(again.files.is_empty(), "{again:?}");
}

// INV-work-3
#[tokio::test]
async fn the_projects_own_repository_is_not_touched() {
    let r = rig("keep-own", "").await;
    r.write("a.txt", "1\n");
    r.git(&["init", "-q"]);
    r.git(&["add", "a.txt"]);
    r.git(&["commit", "-q", "-m", "one"]);
    r.write("staged.txt", "s");
    r.git(&["add", "staged.txt"]);
    let index = std::fs::read(r.dir.join(".git/index")).unwrap();
    let said = r
        .turn(|| {
            r.write("a.txt", "2\n");
            r.git(&["commit", "-q", "-m", "two", "a.txt"]);
        })
        .await;
    let (head, index2) = (
        r.read(".git/logs/HEAD"),
        std::fs::read(r.dir.join(".git/index")).unwrap(),
    );
    assert_ne!(index, index2, "the Bot's own commit moved it");
    r.rewind(said, &[]).await;
    assert_eq!(r.read("a.txt").unwrap(), "1\n");
    assert_eq!(r.read(".git/logs/HEAD"), head);
    assert_eq!(std::fs::read(r.dir.join(".git/index")).unwrap(), index2);
}

#[tokio::test]
async fn ignored_large_and_nested_files_are_left_out_and_never_written_over() {
    let r = rig("keep-ignored", "app").await;
    let top = r.dir.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(top.join(".git")).unwrap();
    std::fs::write(top.join(".gitignore"), "node_modules/\n*.log\n").unwrap();
    std::fs::write(top.join("outside.txt"), "o").unwrap();
    r.write("node_modules/x/i.js", "x");
    r.write("run.log", "x");
    r.write("data.txt", "small");
    std::fs::create_dir_all(r.dir.join("inner")).unwrap();
    Command::new("git")
        .args(["init", "-q"])
        .current_dir(r.dir.join("inner"))
        .status()
        .unwrap();
    let big = || {
        let f = std::fs::File::create(r.dir.join("data.txt")).unwrap();
        f.set_len(git::MAX_FILE + 1).unwrap();
    };
    let said = r
        .turn(|| {
            r.write("run.log", "y");
            r.write("node_modules/x/i.js", "y");
            r.write("src/new.js", "n");
            std::fs::write(top.join("outside.txt"), "changed").unwrap();
            big();
        })
        .await;
    let c = r.keeper.changes(r.thread, Since::LastTurn).await.unwrap();
    assert_eq!(
        names(&c),
        [("data.txt", "deleted"), ("src/new.js", "added")]
    );
    let log = r.keeper.log(r.thread).await.unwrap();
    assert_eq!(body(&log[1])["skipped"], json!(["data.txt", "inner/"]));
    let done = r.rewind(said, &[]).await;
    assert_eq!(
        (done.files, done.yours),
        (vec!["src/new.js".into()], vec!["data.txt".into()])
    );
    assert!(std::fs::metadata(r.dir.join("data.txt")).unwrap().len() > git::MAX_FILE);
    assert_eq!(r.read("run.log").unwrap(), "y");
    assert_eq!(
        std::fs::read_to_string(top.join("outside.txt")).unwrap(),
        "changed"
    );
}

#[tokio::test]
async fn a_message_with_no_snapshot_of_its_own_is_never_given_another_ones() {
    let r = rig("keep-none", "").await;
    r.write("a.txt", "1");
    let lost = r.event("chat.user").await;
    r.event("turn.started").await;
    r.write("a.txt", "2");
    r.turn(|| r.write("a.txt", "3")).await;
    let none = BTreeSet::new();
    let got = r.keeper.rewind(r.thread, lost, &none, false).await;
    assert_eq!(got, Err(KeepError::NotKept));
    assert_eq!(r.read("a.txt").unwrap(), "3");
}

#[tokio::test]
async fn a_message_said_while_a_turn_worked_has_no_before() {
    let r = rig("keep-meanwhile", "").await;
    r.write("a.txt", "1");
    r.keeper.turn_starts(r.thread).await;
    let mut e = NewEvent::new("chat.user", "user", r#"{"text":"x","interjected":true}"#);
    e.thread_id = Some(r.thread);
    let seq = r.db.append(e).await.unwrap();
    r.write("a.txt", "2");
    // the next turn waits for the snapshot of this one's end, though that is made beside it
    r.keeper.turn_ended(0, r.thread);
    r.turn(|| r.write("a.txt", "3")).await;
    r.keeper.turn_ended(0, r.thread);
    r.keeper.turn_starts(r.thread).await;
    let log = r.keeper.log(r.thread).await.unwrap();
    let at: Vec<_> = log.iter().map(|e| text(&body(e), "at").unwrap()).collect();
    assert_eq!(at[at.len() - 2..], ["end", "start"]);
    let got = r
        .keeper
        .rewind(r.thread, seq, &BTreeSet::new(), false)
        .await;
    assert_eq!(got, Err(KeepError::NotKept));
}

#[tokio::test]
async fn an_undo_after_another_turn_is_refused() {
    let r = rig("keep-late", "").await;
    r.write("a.txt", "1");
    let said = r.turn(|| r.write("a.txt", "2")).await;
    let event = r.rewind(said, &[]).await.event.unwrap();
    r.turn(|| r.write("a.txt", "3")).await;
    let got = r.keeper.undo(r.thread, event).await;
    assert_eq!(got, Err(KeepError::NotKept));
    assert_eq!(r.read("a.txt").unwrap(), "3");
}

#[tokio::test]
async fn a_file_in_the_place_of_a_folder_does_not_take_what_is_in_it_along() {
    let r = rig("keep-way", "").await;
    r.write("a", "file");
    let said = r
        .turn(|| {
            std::fs::remove_file(r.dir.join("a")).unwrap();
            r.write("a/bot.txt", "b");
        })
        .await;
    r.write("a/mine.txt", "m");
    let none = BTreeSet::new();
    let got = r.keeper.rewind(r.thread, said, &none, false).await;
    assert_eq!(got, Err(KeepError::InTheWay("a/mine.txt".into())));
    assert_eq!(r.read("a/bot.txt").unwrap(), "b");
    assert_eq!(r.read("a/mine.txt").unwrap(), "m");
    r.rewind(said, &["a/mine.txt"]).await;
    assert_eq!(r.read("a").unwrap(), "file");
}

#[tokio::test]
async fn a_plain_conversation_and_a_gone_project_keep_nothing() {
    let r = rig("keep-plain", "").await;
    let bot = r.db.list_bots(false).await.unwrap()[0].id;
    let plain = r.db.create_thread(bot).await.unwrap().unwrap().id;
    r.keeper.turn_starts(plain).await;
    assert!(r.keeper.log(plain).await.unwrap().is_empty());
    let got = r.keeper.changes(plain, Since::Start).await;
    assert_eq!(got, Err(KeepError::NoProject));
    let got = r.keeper.changes(r.thread, Since::Start).await;
    assert_eq!(got, Err(KeepError::NotKept));
    std::fs::remove_dir_all(&r.dir).unwrap();
    let got = r.keeper.changes(r.thread, Since::Start).await;
    assert_eq!(got, Err(KeepError::NoProject));
}

#[tokio::test]
async fn old_snapshots_and_unused_projects_are_let_go() {
    let r = rig("keep-old", "").await;
    r.write("a.txt", "1");
    r.turn(|| r.write("a.txt", "2")).await;
    let store = r.keeper.store(r.thread).await.unwrap();
    let tree = store.take(false).await.unwrap().tree;
    let old = format!("refs/keep/1/{tree}");
    store
        .git(&["update-ref", &old, &tree], None, None)
        .await
        .unwrap();
    let unused = store.dir().with_file_name("unused");
    std::fs::create_dir_all(&unused).unwrap();
    std::fs::write(unused.join("day"), "1").unwrap();
    assert!(!store.tidy().await.unwrap(), "once a day is enough");
    std::fs::write(store.dir().join("day"), "1").unwrap();
    assert!(store.tidy().await.unwrap());
    store.pack().await;
    let refs = store.git(&["for-each-ref"], None, None).await.unwrap();
    let refs = String::from_utf8(refs).unwrap();
    assert!(
        !refs.contains(&old) && refs.contains("refs/keep/"),
        "{refs}"
    );
    assert!(!unused.exists() && store.has(&tree).await);
}

/// `git gc` removes the folders of objects it has emptied, also between another git making one
/// and writing in it: here that happens all the time instead of once in a long while.
#[tokio::test]
async fn a_folder_that_packing_takes_away_does_not_fail_a_snapshot() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let r = rig("keep-packed", "").await;
    let store = r.keeper.store(r.thread).await.unwrap();
    store.take(true).await.unwrap();
    let objects = store.dir().join("objects");
    let done = Arc::new(AtomicBool::new(false));
    let until = done.clone();
    let packing = std::thread::spawn(move || {
        while !until.load(Ordering::Relaxed) {
            for n in 0..=255 {
                // only an empty folder goes
                let _ = std::fs::remove_dir(objects.join(format!("{n:02x}")));
            }
        }
    });
    let mut failed = Vec::new();
    for n in 0..100 {
        for f in 0..10 {
            r.write(&format!("{f}.txt"), format!("{n} {f}"));
        }
        failed.extend(store.take(true).await.err());
    }
    done.store(true, Ordering::Relaxed);
    packing.join().unwrap();
    assert_eq!(failed, []);
}
