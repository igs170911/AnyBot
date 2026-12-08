//! The parts of `/api` a Bot may not use: logging in, devices, answering its own approval
//! cards, showing secrets, and the streams.

use anybot_gate::clean_path;

/// Why `raw` may not be called, or `None` when it may.
pub(super) fn check(raw: &str) -> Option<String> {
    let lower = raw.to_lowercase();
    // a path that could be read two ways is not worth the risk
    if lower.contains(['%', '\\']) || lower.contains("..") || lower.contains("//") {
        return Some("this path is not allowed".to_owned());
    }
    let path = clean_path(&lower);
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let first = parts.first().copied().unwrap_or("");
    let blocked = ["auth", "devices", "setup", "events", "live", "import"]
        .iter()
        .any(|b| first.starts_with(b))
        || matches!(
            parts.as_slice(),
            ["gate", "answer"]
                | ["threads", _, "decide" | "resume"]
                | ["secrets", _, "reveal"]
                | ["secrets", "recovery", ..]
                | ["machine", "ws"]
                // it takes this computer's password
                | ["system", "needs", "install"]
        );
    blocked.then(|| format!("{path} is only for people: a Bot cannot use it"))
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn what_is_only_for_people_is_refused() {
        for p in [
            "/auth/login",
            "/api/devices",
            "/devices/3",
            "/setup",
            "/gate/answer",
            "/threads/4/decide",
            "/threads/4/resume",
            "/secrets/2/reveal",
            "/secrets/recovery/show",
            "/machine/ws",
            "/events",
            "/events/stream?x=1",
            "/live/1",
            "/import/run",
            "/bots/../auth/login",
            "/%61uth/login",
        ] {
            assert!(check(p).is_some(), "{p}");
        }
    }

    #[test]
    fn the_rest_is_open() {
        for p in [
            "/bots",
            "/api/settings/bot.tools.files?bot=2",
            "/gate/rules",
            "/secrets",
        ] {
            assert!(check(p).is_none(), "{p}");
        }
    }
}
