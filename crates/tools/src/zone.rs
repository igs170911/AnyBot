//! Which time zone is in use: the `system.timezone` setting, or this
//! computer's own when it is empty (FR-set-14). Read anew each time, so a
//! change takes effect at once.

use anybot_core::Zone;
use anybot_store::{Db, ViewCtx};

/// The setting that names the time zone.
pub const TIMEZONE: &str = "system.timezone";

/// This computer's own time zone; UTC when it cannot be told.
pub fn host_zone() -> Zone {
    iana_time_zone::get_timezone()
        .ok()
        .and_then(|n| Zone::named(&n))
        .unwrap_or(Zone::UTC)
}

/// The time zone every local date and clock time is read in.
pub async fn zone(db: &Db) -> Zone {
    let set = db
        .get_setting(TIMEZONE, ViewCtx::default())
        .await
        .ok()
        .and_then(|(v, _)| v.as_str().and_then(Zone::named));
    set.unwrap_or_else(host_zone)
}

#[cfg(test)]
mod tests {
    use anybot_store::Target;
    use serde_json::json;

    use super::*;
    use crate::test_support::temp_db;

    // FR-set-14
    #[tokio::test]
    async fn the_host_zone_until_one_is_picked() {
        let db = temp_db("zone-default");
        assert_eq!(zone(&db).await, host_zone());
        db.set_setting(TIMEZONE, Target::System, json!("Asia/Taipei"), "t")
            .await
            .unwrap();
        assert_eq!(zone(&db).await.name(), "Asia/Taipei");
        let refused = db
            .set_setting(TIMEZONE, Target::System, json!("Asia/Taipe"), "t")
            .await;
        assert!(refused.is_err());
        assert_eq!(zone(&db).await.name(), "Asia/Taipei");
    }
}
