//! The 6-digit code of a login's two-step secret (RFC 6238, HMAC-SHA1, 30 seconds).

use hmac::{Hmac, Mac};
use sha1::Sha1;

/// Seconds a code stays valid.
pub const STEP_SECS: u64 = 30;

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// The secret in the form it is stored: upper-case base32 without spaces,
/// dashes or padding. Accepts a bare secret or an `otpauth://` link. `None`
/// when it is not valid base32.
pub fn normalize(text: &str) -> Option<String> {
    let raw = match text.trim().strip_prefix("otpauth://") {
        Some(rest) => rest
            .split_once('?')?
            .1
            .split('&')
            .find_map(|kv| kv.strip_prefix("secret="))?
            .to_owned(),
        None => text.to_owned(),
    };
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let ok = !clean.is_empty() && clean.bytes().all(|b| ALPHABET.contains(&b));
    ok.then_some(clean)
}

fn decode(secret: &str) -> Option<Vec<u8>> {
    let mut bits: u32 = 0;
    let mut have = 0u32;
    let mut out = Vec::new();
    for b in secret.bytes() {
        let v = ALPHABET.iter().position(|a| *a == b)?;
        bits = (bits << 5) | u32::try_from(v).ok()?;
        have += 5;
        if have >= 8 {
            have -= 8;
            out.push(u8::try_from((bits >> have) & 0xff).ok()?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The code for `secret` (base32) at `unix_secs`, six digits; `None` for a bad secret.
pub fn code(secret: &str, unix_secs: u64) -> Option<String> {
    let key = decode(&normalize(secret)?)?;
    let counter = (unix_secs / STEP_SECS).to_be_bytes();
    let mut mac = Hmac::<Sha1>::new_from_slice(&key).ok()?;
    mac.update(&counter);
    let sum = mac.finalize().into_bytes();
    let offset = usize::from(sum.last()? & 0x0f);
    let word = u32::from_be_bytes([
        sum.get(offset)? & 0x7f,
        *sum.get(offset + 1)?,
        *sum.get(offset + 2)?,
        *sum.get(offset + 3)?,
    ]);
    Some(format!("{:06}", word % 1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 appendix B, SHA-1, secret "12345678901234567890"; the RFC lists
    // eight digits, the last six are what a 6-digit code is.
    const SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    // FR-sec-5
    #[test]
    fn rfc6238_vectors() {
        for (t, want) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code(SECRET, t).as_deref(), Some(want), "t={t}");
        }
    }

    #[test]
    fn normalizes_spacing_case_and_links() {
        assert_eq!(
            normalize("gezd gndv-GY3T QOJQ=").as_deref(),
            Some("GEZDGNDVGY3TQOJQ")
        );
        let link = "otpauth://totp/x:me?issuer=x&secret=gezdgnbv";
        assert_eq!(normalize(link).as_deref(), Some("GEZDGNBV"));
        assert_eq!(normalize("not base32!"), None);
        assert_eq!(normalize("1890"), None);
        assert_eq!(code("zzz!", 1), None);
    }
}
