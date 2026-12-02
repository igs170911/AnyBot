//! Signing in through the protocol: when `session/new` says a login is
//! needed, `authenticate` is called once with a method that needs no one at
//! the keyboard, then `session/new` is tried again.

use serde_json::Value;

/// The method named in `authMethods` that AnyBot may call by itself.
///
/// `oauth-personal` (Gemini's Google login) is used when offered: it answers
/// from the login the user already did on this computer. Otherwise the one
/// and only method is used if it is a plain agent method (no `type`, or
/// `agent`); methods that run a terminal or ask for a key are left to the
/// user, who is told to sign in on the computer.
pub(super) fn pick(init: &Value) -> Option<String> {
    let methods = init.get("authMethods").and_then(Value::as_array)?;
    let id = |m: &Value| m.get("id").and_then(Value::as_str).map(str::to_owned);
    if let Some(m) = methods
        .iter()
        .find(|m| m.get("id").and_then(Value::as_str) == Some("oauth-personal"))
    {
        return id(m);
    }
    let [only] = methods.as_slice() else {
        return None;
    };
    let plain = matches!(
        only.get("type").and_then(Value::as_str),
        None | Some("agent")
    );
    plain.then(|| id(only)).flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::pick;

    #[test]
    fn picks_a_method_that_needs_no_keyboard() {
        let g = json!({ "authMethods": [
            { "id": "oauth-personal" }, { "id": "gemini-api-key" }, { "id": "vertex-ai" }] });
        assert_eq!(pick(&g).as_deref(), Some("oauth-personal"));
        let one = json!({ "authMethods": [{ "id": "cursor_login" }] });
        assert_eq!(pick(&one).as_deref(), Some("cursor_login"));
        let terminal = json!({ "authMethods": [{ "id": "login", "type": "terminal" }] });
        assert_eq!(pick(&terminal), None);
        let two = json!({ "authMethods": [{ "id": "a" }, { "id": "b" }] });
        assert_eq!(pick(&two), None);
        assert_eq!(pick(&json!({ "authMethods": [] })), None);
    }
}
