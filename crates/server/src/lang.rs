//! Which language the server writes in for a device (its `appearance.language`).

use anybot_core::Lang;
use anybot_store::ViewCtx;

use crate::state::AppState;

/// The language chosen on `device_id`; Chinese when unknown or unreadable.
pub(crate) async fn of_device(state: &AppState, device_id: &str) -> Lang {
    let ctx = ViewCtx {
        bot: None,
        device: Some(device_id.to_owned()),
    };
    match state.db().get_setting("appearance.language", ctx).await {
        Ok((v, _)) => Lang::parse(v.as_str().unwrap_or("")),
        Err(_) => Lang::ZhTw,
    }
}
