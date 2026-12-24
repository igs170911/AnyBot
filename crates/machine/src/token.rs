//! What a hand checks before it runs anything: the permit of this session (FR-mach-8, NFR-sys-15).
//!
//! The host checks the gate's permit, then signs one of its own for the hand
//! with the key it gave that session. The hand's tools verify it through
//! [`SessionCheck`], so a call that arrives without it, with other arguments,
//! for another call or too late never runs.

use std::sync::{Arc, Mutex};

use anybot_tools::{PermitCheck, ToolContext};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// How long a signed call stays good, in milliseconds.
pub const TTL_MS: i64 = 5 * 60 * 1000;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// HMAC-SHA256.
fn mac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut block = [0u8; 64];
    let k: Vec<u8> = if key.len() > 64 {
        Sha256::digest(key).to_vec()
    } else {
        key.to_vec()
    };
    block[..k.len()].copy_from_slice(&k);
    let pad = |b: u8| -> Vec<u8> { block.iter().map(|x| x ^ b).collect() };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    inner.update(data);
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().to_vec()
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn args_hash(args: &Value) -> String {
    hex(&Sha256::digest(args.to_string().as_bytes()))
}

/// A permit for one call, signed with the session key.
pub fn sign(
    key: &str,
    bot_id: i64,
    call_id: &str,
    tool: &str,
    args: &Value,
    now_ms: i64,
) -> String {
    let claims = format!(
        "{bot_id}|{call_id}|{tool}|{}|{}",
        args_hash(args),
        now_ms + TTL_MS
    );
    let sig = mac(key.as_bytes(), claims.as_bytes());
    format!("{}.{}", hex(claims.as_bytes()), hex(&sig))
}

/// Why a permit is no good.
fn check(
    key: &str,
    token: &str,
    tool: &str,
    args: &Value,
    ctx: &ToolContext,
    now_ms: i64,
) -> Result<(), &'static str> {
    let (body, sig) = token.split_once('.').ok_or("no permit")?;
    let (body, sig) = (unhex(body).ok_or("forged")?, unhex(sig).ok_or("forged")?);
    if !same(&mac(key.as_bytes(), &body), &sig) {
        return Err("forged");
    }
    let text = String::from_utf8(body).map_err(|_| "forged")?;
    let parts: Vec<&str> = text.split('|').collect();
    let [bot, call, name, hash, exp] = parts[..] else {
        return Err("forged");
    };
    if bot.parse::<i64>().ok() != Some(ctx.bot_id) || call != ctx.call_id {
        return Err("for another call");
    }
    if name != tool || hash != args_hash(args) {
        return Err("for another call");
    }
    if now_ms > exp.parse::<i64>().map_err(|_| "forged")? {
        return Err("expired");
    }
    Ok(())
}

/// The permit check of a hand's tools: refuses everything until a session
/// has given its key, and again when the session ends.
#[derive(Clone, Default)]
pub struct SessionCheck {
    key: Arc<Mutex<Option<String>>>,
}

impl std::fmt::Debug for SessionCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionCheck")
    }
}

impl SessionCheck {
    /// A session began: its permits are signed with `key`.
    pub fn begin(&self, key: String) {
        *self
            .key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(key);
    }

    /// The session ended.
    pub fn end(&self) {
        *self
            .key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

impl PermitCheck for SessionCheck {
    fn verify(&self, tool: &str, args: &Value, ctx: &ToolContext) -> Result<(), String> {
        let key = self
            .key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .ok_or_else(|| "no session".to_owned())?;
        check(&key, ctx.permit.token(), tool, args, ctx, now_ms()).map_err(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::Permit;
    use serde_json::json;

    use super::*;

    fn ctx(permit: &str) -> ToolContext {
        let db = anybot_tools::test_support::temp_db("machine-token");
        let (_tx, stop) = tokio::sync::watch::channel(false);
        ToolContext {
            db,
            bot_id: 1,
            thread_id: 1,
            turn_id: 1,
            step: 0,
            call_id: "c1".into(),
            stop,
            permit: Permit::signed(permit.to_owned()),
            sees: false,
            more: None,
        }
    }

    // FR-mach-8
    #[test]
    fn only_a_permit_signed_for_this_call_in_this_session_passes() {
        let args = json!({"command": "ls"});
        let token = sign("k", 1, "c1", "shell", &args, now_ms());
        let check = SessionCheck::default();
        let c = ctx(&token);
        assert!(check.verify("shell", &args, &c).is_err(), "no session yet");
        check.begin("k".into());
        assert!(check.verify("shell", &args, &c).is_ok());
        assert!(check.verify("read_file", &args, &c).is_err());
        assert!(
            check
                .verify("shell", &json!({"command": "rm"}), &c)
                .is_err()
        );
        assert!(check.verify("shell", &args, &ctx("")).is_err());
        assert!(check.verify("shell", &args, &ctx("a.b")).is_err());
        let other = sign("other", 1, "c1", "shell", &args, now_ms());
        assert!(check.verify("shell", &args, &ctx(&other)).is_err());
        let old = sign("k", 1, "c1", "shell", &args, now_ms() - 2 * TTL_MS);
        assert!(check.verify("shell", &args, &ctx(&old)).is_err());
        let wrong_call = sign("k", 1, "c2", "shell", &args, now_ms());
        assert!(check.verify("shell", &args, &ctx(&wrong_call)).is_err());
        check.end();
        assert!(check.verify("shell", &args, &c).is_err());
    }

    // FR-mach-8: a permit whose words were made up, and a key longer than one block
    #[test]
    fn a_signed_text_that_is_no_permit_is_forged_and_the_key_is_never_shown() {
        let key = "k".repeat(100);
        let args = json!({"command": "ls"});
        let good = sign(&key, 1, "c1", "shell", &args, now_ms());
        assert!(check(&key, &good, "shell", &args, &ctx(""), now_ms()).is_ok());
        let other = "k".repeat(99);
        assert!(check(&other, &good, "shell", &args, &ctx(""), now_ms()).is_err());

        let body = b"only|three|parts";
        let odd = format!("{}.{}", hex(body), hex(&mac(key.as_bytes(), body)));
        let why = check(&key, &odd, "shell", &args, &ctx(""), now_ms());
        assert_eq!(why, Err("forged"));

        let session = SessionCheck::default();
        session.begin("secret-key".to_owned());
        assert!(!format!("{session:?}").contains("secret-key"));
    }
}
