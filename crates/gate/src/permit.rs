//! The permit (NFR-gate-1): what the gate hands over with its 「allow」, and
//! the only thing a tool is run with. It is signed, names the call it is for
//! and runs out, so a machine that runs a tool for AnyBot (M4) can check it
//! without asking again.

use rand_core::{OsRng, RngCore};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// How long a permit holds, in milliseconds.
pub const PERMIT_TTL_MS: i64 = 5 * 60 * 1000;

pub use anybot_tools::Permit;
use anybot_tools::{PermitCheck, ToolContext};

/// What a valid permit says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    /// The Bot.
    pub bot_id: i64,
    /// The call it was given for.
    pub call_id: String,
    /// The tool.
    pub tool: String,
    /// Whether it only holds for a run in the box.
    pub boxed: bool,
    /// When it runs out, in milliseconds since the Unix epoch.
    pub expires_ms: i64,
}

/// Why a permit was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermitError {
    /// Not made by this gate, or changed since.
    Forged,
    /// Made for another tool, other arguments, another Bot or another call.
    WrongCall,
    /// Too old.
    Expired,
}

/// Makes and checks permits; the key is made when the program starts.
#[derive(Clone)]
pub struct Permits {
    key: [u8; 32],
}

impl std::fmt::Debug for Permits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Permits")
    }
}

impl Default for Permits {
    fn default() -> Self {
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        Self { key }
    }
}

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
    block[..key.len()].copy_from_slice(key);
    let pad = |b: u8| -> Vec<u8> { block.iter().map(|k| k ^ b).collect() };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    inner.update(data);
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().to_vec()
}

/// A field written in hex, as text.
fn text_of(hexed: &str) -> Result<String, PermitError> {
    let bytes = unhex(hexed).ok_or(PermitError::Forged)?;
    String::from_utf8(bytes).map_err(|_| PermitError::Forged)
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn args_hash(args: &Value) -> String {
    hex(&Sha256::digest(args.to_string().as_bytes()))
}

impl Permits {
    /// Sign a permit for one call, run as the rules let it.
    #[cfg(test)]
    pub(crate) fn issue(
        &self,
        bot_id: i64,
        call_id: &str,
        tool: &str,
        args: &Value,
        now_ms: i64,
    ) -> Permit {
        self.sign((bot_id, call_id), (tool, args), false, now_ms)
    }

    /// Sign a permit for one call: which Bot's call it is, the tool with its arguments, and
    /// whether it may only run in the box.
    pub(crate) fn sign(
        &self,
        (bot_id, call_id): (i64, &str),
        (tool, args): (&str, &Value),
        boxed: bool,
        now_ms: i64,
    ) -> Permit {
        let claims = format!(
            "{bot_id}|{}|{}|{}|{}|{}",
            hex(call_id.as_bytes()),
            hex(tool.as_bytes()),
            args_hash(args),
            u8::from(boxed),
            now_ms.saturating_add(PERMIT_TTL_MS)
        );
        let sig = mac(&self.key, claims.as_bytes());
        let token = format!("{}.{}", hex(claims.as_bytes()), hex(&sig));
        if boxed {
            Permit::boxed(token)
        } else {
            Permit::signed(token)
        }
    }

    /// Check a token for running `tool` with `args` at `now_ms`.
    pub fn verify(
        &self,
        token: &str,
        tool: &str,
        args: &Value,
        now_ms: i64,
    ) -> Result<Claims, PermitError> {
        let (body, sig) = token.split_once('.').ok_or(PermitError::Forged)?;
        let (body, sig) = (
            unhex(body).ok_or(PermitError::Forged)?,
            unhex(sig).ok_or(PermitError::Forged)?,
        );
        if !same(&mac(&self.key, &body), &sig) {
            return Err(PermitError::Forged);
        }
        let text = String::from_utf8(body).map_err(|_| PermitError::Forged)?;
        let parts: Vec<&str> = text.split('|').collect();
        let [bot, call, name, hash, boxed, exp] = parts[..] else {
            return Err(PermitError::Forged);
        };
        let (bot_id, expires_ms) = (
            bot.parse().map_err(|_| PermitError::Forged)?,
            exp.parse().map_err(|_| PermitError::Forged)?,
        );
        // call id and tool name are written in hex: they may hold any character, `|` too
        let (call, name) = (text_of(call)?, text_of(name)?);
        if name != tool || hash != args_hash(args) {
            return Err(PermitError::WrongCall);
        }
        if now_ms > expires_ms {
            return Err(PermitError::Expired);
        }
        Ok(Claims {
            bot_id,
            call_id: call,
            tool: name,
            boxed: boxed == "1",
            expires_ms,
        })
    }
}

impl PermitError {
    /// Why, for the model.
    pub fn reason(self) -> &'static str {
        match self {
            Self::Forged => "forged",
            Self::WrongCall => "for another call",
            Self::Expired => "expired",
        }
    }
}

impl Permits {
    /// [`Permits::verify`], and the permit must be for this Bot and call.
    pub fn verify_for(
        &self,
        tool: &str,
        args: &Value,
        ctx: &ToolContext,
        now_ms: i64,
    ) -> Result<Claims, PermitError> {
        let c = self.verify(ctx.permit.token(), tool, args, now_ms)?;
        // a permit for the box never runs anything outside it
        if c.bot_id != ctx.bot_id || c.call_id != ctx.call_id || c.boxed != ctx.permit.is_boxed() {
            return Err(PermitError::WrongCall);
        }
        Ok(c)
    }
}

impl PermitCheck for Permits {
    fn verify(&self, tool: &str, args: &Value, ctx: &ToolContext) -> Result<(), String> {
        self.verify_for(tool, args, ctx, super::now_ms())
            .map(|_| ())
            .map_err(|e| e.reason().to_owned())
    }
}

#[cfg(test)]
mod invariants_tests;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_permit_verifies_for_its_own_call_only() {
        let p = Permits::default();
        let args = json!({"command": "ls"});
        let permit = p.issue(7, "c1", "shell", &args, 1_000);
        let ok = p.verify(permit.token(), "shell", &args, 2_000).unwrap();
        assert_eq!((ok.bot_id, ok.call_id.as_str()), (7, "c1"));
        assert_eq!(
            p.verify(permit.token(), "edit_file", &args, 2_000),
            Err(PermitError::WrongCall)
        );
        assert_eq!(
            p.verify(permit.token(), "shell", &json!({"command": "rm x"}), 2_000),
            Err(PermitError::WrongCall)
        );
        let on_host = p.issue(
            7,
            "c2",
            "shell",
            &json!({"command": "ls", "machine": "host"}),
            1_000,
        );
        assert_eq!(
            p.verify(
                on_host.token(),
                "shell",
                &json!({"command": "ls", "machine": "mac"}),
                2_000,
            ),
            Err(PermitError::WrongCall)
        );
        assert_eq!(
            p.verify(permit.token(), "shell", &args, 1_000 + PERMIT_TTL_MS + 1),
            Err(PermitError::Expired)
        );
    }

    // NFR-sys-15
    #[test]
    fn forged_or_foreign_permits_are_refused() {
        let (a, b) = (Permits::default(), Permits::default());
        let args = json!({});
        let permit = a.issue(1, "c", "now", &args, 0);
        assert_eq!(
            b.verify(permit.token(), "now", &args, 1),
            Err(PermitError::Forged)
        );
        assert_eq!(a.verify("", "now", &args, 1), Err(PermitError::Forged));
        assert_eq!(a.verify("zz.zz", "now", &args, 1), Err(PermitError::Forged));
        let (body, sig) = permit.token().split_once('.').unwrap();
        let tampered = format!("{}.{sig}", body.replacen('3', "4", 1));
        assert_eq!(
            a.verify(&tampered, "now", &args, 1),
            Err(PermitError::Forged)
        );
        assert_eq!(
            a.verify(Permit::unchecked().token(), "now", &args, 1),
            Err(PermitError::Forged)
        );
    }

    fn ctx(permit: Permit, bot_id: i64, call_id: &str) -> ToolContext {
        ToolContext {
            db: anybot_tools::test_support::temp_db("permit-ctx"),
            bot_id,
            thread_id: 1,
            turn_id: 1,
            step: 1,
            call_id: call_id.into(),
            stop: tokio::sync::watch::channel(false).1,
            permit,
            sees: false,
            more: None,
        }
    }

    // NFR-gate-1
    #[tokio::test]
    async fn the_tools_check_refuses_forged_expired_and_other_calls() {
        let p = Permits::default();
        let args = json!({"path": "a.txt", "old": "x", "new": "y"});
        let now = super::super::now_ms();
        let good = p.issue(7, "c1", "edit_file", &args, now);
        let check: &dyn PermitCheck = &p;
        assert_eq!(
            check.verify("edit_file", &args, &ctx(good.clone(), 7, "c1")),
            Ok(())
        );
        let other_args = json!({"path": "~/.ssh/id_rsa", "old": "x", "new": "y"});
        let refused =
            |tool: &str, a: &Value, c: ToolContext| check.verify(tool, a, &c).unwrap_err();
        assert_eq!(
            refused("edit_file", &other_args, ctx(good.clone(), 7, "c1")),
            "for another call"
        );
        assert_eq!(
            refused("shell", &args, ctx(good.clone(), 7, "c1")),
            "for another call"
        );
        assert_eq!(
            refused("edit_file", &args, ctx(good.clone(), 8, "c1")),
            "for another call"
        );
        assert_eq!(
            refused("edit_file", &args, ctx(good, 7, "c2")),
            "for another call"
        );
        let old = p.issue(7, "c1", "edit_file", &args, now - PERMIT_TTL_MS - 1_000);
        assert_eq!(refused("edit_file", &args, ctx(old, 7, "c1")), "expired");
        let foreign = Permits::default().issue(7, "c1", "edit_file", &args, now);
        assert_eq!(refused("edit_file", &args, ctx(foreign, 7, "c1")), "forged");
        let made_up = Permit::signed("6869.00".into());
        assert_eq!(refused("edit_file", &args, ctx(made_up, 7, "c1")), "forged");
        assert_eq!(
            refused("edit_file", &args, ctx(Permit::unchecked(), 7, "c1")),
            "forged"
        );
    }

    // INV-box-3
    #[test]
    fn a_permit_for_the_box_cannot_be_made_one_for_outside_it() {
        let p = Permits::default();
        let args = json!({"command": "python3 a.py"});
        let sign = |b| p.sign((7, "c1"), ("shell", &args), b, super::super::now_ms());
        let check = |permit| PermitCheck::verify(&p, "shell", &args, &ctx(permit, 7, "c1"));
        assert_eq!(check(sign(true)), Ok(()));
        assert_eq!(check(sign(false)), Ok(()));
        let taken_out = Permit::signed(sign(true).token().to_owned());
        assert!(check(taken_out).is_err());
        let put_in = Permit::boxed(sign(false).token().to_owned());
        assert!(check(put_in).is_err());
    }

    #[test]
    fn hmac_matches_a_known_answer() {
        // RFC 4231, test case 2
        let key = b"Jefe";
        let got = hex(&mac(key, b"what do ya want for nothing?"));
        assert_eq!(
            got,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
