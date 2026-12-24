//! The sign-in of the test server (`--oauth[=<seconds a token lives>]`): discovery, registration, a page that
//! says yes at once, and tokens. A renewal token works once; used again, the whole sign-in is taken back.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

static LIVES: AtomicU64 = AtomicU64::new(0);
static MADE: AtomicU64 = AtomicU64::new(0);
/// The access and renewal tokens that work now.
static GOOD: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// A sign-in is asked for; a token lives this many seconds.
pub fn turn_on(seconds: u64) {
    LIVES.store(seconds, Ordering::SeqCst);
}

fn on() -> bool {
    LIVES.load(Ordering::SeqCst) > 0
}

fn good<T>(f: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    let mut all = GOOD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(all.get_or_insert_default())
}

fn tokens() -> Value {
    let n = MADE.fetch_add(1, Ordering::SeqCst);
    let (access, renew) = (format!("access-token-{n}"), format!("renewal-token-{n}"));
    good(|g| {
        g.clear();
        g.insert(access.clone());
        g.insert(renew.clone());
    });
    json!({"access_token": access, "refresh_token": renew, "token_type": "Bearer",
        "expires_in": LIVES.load(Ordering::SeqCst)})
}

fn field(query: &str, key: &str) -> String {
    query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_owned())
        .unwrap_or_default()
}

fn decoded(text: &str) -> String {
    text.replace("%3A", ":").replace("%2F", "/")
}

/// A request without a token that works is refused, saying where to read how to sign in.
pub fn refused(base: &str, authorization: &str) -> Option<String> {
    let token = authorization.strip_prefix("Bearer ").unwrap_or_default();
    if !on() || good(|g| g.contains(token)) {
        return None;
    }
    Some(format!(
        "WWW-Authenticate: Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource\"\r\n"
    ))
}

/// The answer of the sign-in's own addresses: status, more headers and the body.
pub fn answer(base: &str, target: &str, body: &str) -> Option<(&'static str, String, String)> {
    if !on() {
        return None;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let fine = |v: Value| Some(("200 OK", String::new(), v.to_string()));
    if path.starts_with("/.well-known/oauth-protected-resource") {
        return fine(json!({"resource": format!("{base}/mcp"), "authorization_servers": [base]}));
    }
    match path {
        "/.well-known/oauth-authorization-server" => fine(json!({
            "issuer": base,
            "authorization_endpoint": format!("{base}/authorize"),
            "token_endpoint": format!("{base}/token"),
            "registration_endpoint": format!("{base}/register"),
            "response_types_supported": ["code"],
            "code_challenge_methods_supported": ["S256"],
        })),
        "/register" => {
            let asked: Value = serde_json::from_str(body).unwrap_or_default();
            fine(json!({"client_id": "client-1", "redirect_uris": asked["redirect_uris"]}))
        }
        "/authorize" => {
            let back = decoded(&field(query, "redirect_uri"));
            let to = format!("{back}?code=code-1&state={}", field(query, "state"));
            Some(("302 Found", format!("Location: {to}\r\n"), String::new()))
        }
        "/token" => {
            let renew = field(body, "refresh_token");
            let fine_code = field(body, "code") == "code-1";
            if fine_code || good(|g| g.contains(&renew)) {
                return fine(tokens());
            }
            good(HashSet::clear);
            let no = json!({"error": "invalid_grant"}).to_string();
            Some(("400 Bad Request", String::new(), no))
        }
        // for the tests: the person took the sign-in back at the service
        "/revoke" => {
            good(HashSet::clear);
            fine(json!({}))
        }
        _ => None,
    }
}
