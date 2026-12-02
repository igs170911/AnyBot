//! The permit (NFR-gate-1): what the gate hands over with its 「allow」, and
//! the only thing a tool is run with. It is signed, names the call it is for
//! and runs out, so a machine that runs a tool for AnyBot (M4) can check it
//! without asking again.

use rand_core::{OsRng, RngCore};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// How long a permit holds, in milliseconds.
pub const PERMIT_TTL_MS: i64 = 5 * 60 * 1000;

/// A permit to run one call. Only the gate can make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    token: String,
}

impl Permit {
    /// The signed text, for handing to another machine.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// A permit nobody signed: what the open gate (no rules at all, tests)
    /// hands out. It never verifies.
    pub(crate) fn unchecked() -> Self {
        Self {
            token: String::new(),
        }
    }
}

/// What a valid permit says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    /// The Bot.
    pub bot_id: i64,
    /// The call it was given for.
    pub call_id: String,
    /// The tool.
    pub tool: String,
    /// When it runs out, in milliseconds since the Unix epoch.
    pub expires_ms: i64,
}

/// Why a permit was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermitError {
    /// Not made by this gate, or changed since.
    Forged,
    /// Made for another tool or other arguments.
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

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn args_hash(args: &Value) -> String {
    hex(&Sha256::digest(args.to_string().as_bytes()))
}

impl Permits {
    /// Sign a permit for one call.
    pub(super) fn issue(
        &self,
        bot_id: i64,
        call_id: &str,
        tool: &str,
        args: &Value,
        now_ms: i64,
    ) -> Permit {
        let claims = format!(
            "{bot_id}|{call_id}|{tool}|{}|{}",
            args_hash(args),
            now_ms + PERMIT_TTL_MS
        );
        let sig = mac(&self.key, claims.as_bytes());
        Permit {
            token: format!("{}.{}", hex(claims.as_bytes()), hex(&sig)),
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
        let [bot, call, name, hash, exp] = parts[..] else {
            return Err(PermitError::Forged);
        };
        let (bot_id, expires_ms) = (
            bot.parse().map_err(|_| PermitError::Forged)?,
            exp.parse().map_err(|_| PermitError::Forged)?,
        );
        if name != tool || hash != args_hash(args) {
            return Err(PermitError::WrongCall);
        }
        if now_ms > expires_ms {
            return Err(PermitError::Expired);
        }
        Ok(Claims {
            bot_id,
            call_id: call.to_owned(),
            tool: name.to_owned(),
            expires_ms,
        })
    }
}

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
        assert_eq!(
            p.verify(permit.token(), "shell", &args, 1_000 + PERMIT_TTL_MS + 1),
            Err(PermitError::Expired)
        );
    }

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
