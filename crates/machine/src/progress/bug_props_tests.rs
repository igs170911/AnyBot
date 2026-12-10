//! Property tests for the fixed progress-before-Done bug (#689).

use std::sync::atomic::{AtomicU32, Ordering};

use anybot_tools::test_support::setup;
use proptest::prelude::*;
use tokio::sync::mpsc;

use super::{flush, forward};
use crate::proto::PROGRESS;
use crate::{Asker, Msg};

static N: AtomicU32 = AtomicU32::new(0);

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    // bug: f1d71610
    #[test]
    fn once_the_call_is_flushed_every_line_it_printed_is_already_on_the_wire_in_order(
        lines in proptest::collection::vec("[a-z0-9 ]{1,12}", 1..25),
    ) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let k = N.fetch_add(1, Ordering::Relaxed);
        rt.block_on(async {
            let s = setup(&format!("machine-progress-prop{k}"), 0).await;
            let asker = Asker::default();
            let (tx, mut rx) = mpsc::channel(64);
            asker.begin(tx.clone());
            asker.track("c1", "c1-9");
            let from = s.db.tail_seq().await.unwrap_or(0);
            tokio::spawn(forward(s.db.clone(), asker.clone(), tx, from));
            let (ctx, _stop) = s.ctx("c1");
            for l in &lines {
                ctx.progress(l).await;
            }
            // the hand does this before it sends the call's Done
            flush(&s.db, &asker).await;
            let mut got = Vec::new();
            while let Ok(Msg::Stream { id, kind, data }) = rx.try_recv() {
                prop_assert_eq!((id.as_str(), kind.as_str()), ("c1-9", PROGRESS));
                got.push(data);
            }
            prop_assert_eq!(got, lines);
            Ok(())
        })?;
    }
}
