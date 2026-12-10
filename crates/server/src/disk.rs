//! A full disk (wiki 11, 「磁碟滿了」): while the store cannot write, try again
//! every 30 seconds; the first write that goes through clears the state and
//! the red bar on the page goes away (the Bots stay idle until someone talks
//! to them or the normal resume rules apply).

use std::time::Duration;

use crate::state::AppState;

/// How long to wait between two tries while the disk is full.
pub(crate) const RETRY: Duration = Duration::from_secs(30);

/// Run until the server stops.
pub(crate) async fn retry_while_full(state: AppState) {
    let stop = state.shutting_down();
    tokio::pin!(stop);
    loop {
        tokio::select! {
            () = tokio::time::sleep(RETRY) => {}
            () = &mut stop => return,
        }
        if state.db().disk_full() && state.db().probe_disk().await {
            eprintln!("the disk has room again: writes work, the Bots are idle");
        }
    }
}
