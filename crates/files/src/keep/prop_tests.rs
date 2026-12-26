//! Whatever the Bot and the person did: going back restores what the Bot did, and only that.

use std::collections::BTreeSet;
use std::path::Path;

use proptest::prelude::*;

use super::tests::{rig, saved_at_another_time};

/// One thing done to the project's files.
#[derive(Debug, Clone)]
enum Do {
    Write(usize, u8),
    Delete(usize),
    /// Saved once more as it is: the same bytes in a file with another time.
    Again(usize),
}

const PATHS: [&str; 5] = ["a.txt", "b c.txt", "d/字.txt", "d/e/f", "-x"];

fn deeds() -> impl Strategy<Value = Vec<Do>> {
    let one = prop_oneof![
        (0..PATHS.len(), 0..4u8).prop_map(|(p, t)| Do::Write(p, t)),
        (0..PATHS.len()).prop_map(Do::Delete),
        (0..PATHS.len()).prop_map(Do::Again),
    ];
    proptest::collection::vec(one, 0..4)
}

fn act(dir: &Path, deeds: &[Do]) {
    for d in deeds {
        match d {
            Do::Write(p, t) => {
                let path = dir.join(PATHS[*p]);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, [b'l', *t, b'\r', b'\n']).unwrap();
            }
            Do::Delete(p) => {
                let _ = std::fs::remove_file(dir.join(PATHS[*p]));
            }
            Do::Again(p) => {
                let path = dir.join(PATHS[*p]);
                if path.is_file() {
                    saved_at_another_time(&path);
                }
            }
        }
    }
}

fn files(dir: &Path) -> Vec<Option<Vec<u8>>> {
    PATHS
        .iter()
        .map(|p| std::fs::read(dir.join(p)).ok())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, ..ProptestConfig::default() })]

    // INV-work-4
    #[test]
    fn going_back_restores_the_bots_files_and_leaves_the_persons(
        rounds in proptest::collection::vec((deeds(), deeds()), 1..4),
        to in 0..3usize,
    ) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let r = rig("keep-prop", "").await;
            let (mut said, mut before) = (Vec::new(), Vec::new());
            let mut mine = vec![BTreeSet::new(); rounds.len()];
            for (i, (bot, person)) in rounds.iter().enumerate() {
                before.push(files(&r.dir));
                said.push(r.turn(|| act(&r.dir, bot)).await);
                let was = files(&r.dir);
                act(&r.dir, person);
                for (p, (a, b)) in was.iter().zip(files(&r.dir)).enumerate() {
                    if *a != b {
                        mine[..=i].iter_mut().for_each(|m| { m.insert(p); });
                    }
                }
            }
            let to = to.min(rounds.len() - 1);
            let now = files(&r.dir);
            let done = r.rewind(said[to], &[]).await;
            let after = files(&r.dir);
            for p in 0..PATHS.len() {
                let want = if mine[to].contains(&p) { &now[p] } else { &before[to][p] };
                assert_eq!(&after[p], want, "{} {:?}", PATHS[p], done);
            }
            if let Some(e) = done.event {
                r.keeper.undo(r.thread, e).await.unwrap();
            }
            assert_eq!(files(&r.dir), now, "undone");
        });
    }
}
