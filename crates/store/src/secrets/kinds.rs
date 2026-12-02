//! The logins, cards and contacts: what each must contain, what a list may show, what is sealed.
//!
//! The sensitive fields of one secret are sealed together as a JSON object
//! (the "payload"); the fields a list may show go into `meta_json` in the clear.
//!
//! | kind | payload | meta |
//! |---|---|---|
//! | login | `sites`, `username`, `password`, `totp` | `sites`, `username`, `has_totp` |
//! | card | `number`, `expiry`, `cvv`, `holder`, `billing` | `brand`, `last4`, `expiry` |
//! | contact | `name`, `address`, `phone`, `email` | none |

use serde_json::{Map, Value, json};

use super::records::Kind;
use super::totp;
use crate::error::{Error, Result};

/// Most websites one login may list.
pub const MAX_SITES: usize = 10;

/// A validated payload and what may be shown of it.
pub(super) struct Prepared {
    /// The JSON text to seal.
    pub payload: String,
    /// The JSON text for `meta_json`.
    pub meta: String,
}

fn bad(code: &str) -> Error {
    Error::bad_secret(code, &[])
}

fn text(f: &Map<String, Value>, key: &str) -> String {
    f.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Whether `digits` passes the Luhn check.
pub fn luhn(digits: &str) -> bool {
    let mut sum = 0u32;
    for (i, c) in digits.chars().rev().enumerate() {
        let Some(mut d) = c.to_digit(10) else {
            return false;
        };
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    !digits.is_empty() && sum.is_multiple_of(10)
}

/// The card network a number belongs to, as a short name (`card` if unknown).
pub fn brand_of(number: &str) -> &'static str {
    let n = |len: usize| number.get(..len).and_then(|p| p.parse::<u32>().ok());
    let (p1, p2, p3, p4) = (n(1), n(2), n(3), n(4));
    match (p1, p2, p3, p4) {
        (Some(4), ..) => "visa",
        (_, Some(34 | 37), ..) => "amex",
        (_, Some(51..=55), ..) | (.., Some(2221..=2720)) => "mastercard",
        (_, Some(65), ..) | (.., Some(6011)) => "discover",
        (_, _, _, Some(3528..=3589)) => "jcb",
        (_, Some(62), ..) => "unionpay",
        (_, Some(36 | 38), ..) | (_, _, Some(300..=305), _) => "diners",
        _ => "card",
    }
}

fn login(f: &Map<String, Value>) -> Result<Prepared> {
    let sites: Vec<String> = f
        .get("sites")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if sites.len() > MAX_SITES {
        return Err(bad("secret_sites_many"));
    }
    if sites.iter().any(|s| s.chars().count() > 200) {
        return Err(bad("secret_site_long"));
    }
    let (username, password) = (text(f, "username"), f.get("password"));
    let password = password.and_then(Value::as_str).unwrap_or_default();
    if password.is_empty() {
        return Err(bad("secret_login_password"));
    }
    let raw_totp = text(f, "totp");
    let totp = if raw_totp.is_empty() {
        String::new()
    } else {
        totp::normalize(&raw_totp).ok_or_else(|| bad("secret_totp_bad"))?
    };
    Ok(Prepared {
        payload: json!({"sites": sites, "username": username, "password": password, "totp": totp})
            .to_string(),
        meta: json!({"sites": sites, "username": username, "has_totp": !totp.is_empty()})
            .to_string(),
    })
}

/// `MM/YY` from `MM/YY`, `MM/YYYY`, `MMYY` or `MM-YY`.
fn expiry_of(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let (m, y) = match digits.len() {
        4 => (&digits[..2], &digits[2..]),
        6 => (&digits[..2], &digits[4..]),
        _ => return None,
    };
    (1..=12)
        .contains(&m.parse::<u32>().ok()?)
        .then(|| format!("{m}/{y}"))
}

fn card(f: &Map<String, Value>) -> Result<Prepared> {
    let number: String = text(f, "number")
        .chars()
        .filter(|c| !matches!(c, ' ' | '-'))
        .collect();
    if !(12..=19).contains(&number.len()) || !number.chars().all(|c| c.is_ascii_digit()) {
        return Err(bad("secret_card_number"));
    }
    if !luhn(&number) {
        return Err(bad("secret_card_luhn"));
    }
    let expiry = expiry_of(&text(f, "expiry")).ok_or_else(|| bad("secret_card_expiry"))?;
    let cvv = text(f, "cvv");
    if !cvv.is_empty()
        && (!(3..=4).contains(&cvv.len()) || !cvv.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(bad("secret_card_cvv"));
    }
    let last4 = number.get(number.len() - 4..).unwrap_or_default();
    Ok(Prepared {
        payload: json!({
            "number": number, "expiry": expiry, "cvv": cvv,
            "holder": text(f, "holder"), "billing": text(f, "billing"),
        })
        .to_string(),
        meta: json!({"brand": brand_of(&number), "last4": last4, "expiry": expiry}).to_string(),
    })
}

fn contact(f: &Map<String, Value>) -> Result<Prepared> {
    let (name, address) = (text(f, "name"), text(f, "address"));
    let (phone, email) = (text(f, "phone"), text(f, "email"));
    if [&name, &address, &phone, &email]
        .iter()
        .all(|v| v.is_empty())
    {
        return Err(bad("secret_contact_empty"));
    }
    if !email.is_empty() && !email.contains('@') {
        return Err(bad("secret_contact_email"));
    }
    let phone_ok = phone
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '(' | ')' | ' ' | '#' | '*'));
    if !phone_ok {
        return Err(bad("secret_contact_phone"));
    }
    Ok(Prepared {
        payload: json!({"name": name, "address": address, "phone": phone, "email": email})
            .to_string(),
        meta: "{}".to_owned(),
    })
}

fn object(fields: &Value) -> Result<&Map<String, Value>> {
    fields.as_object().ok_or_else(|| bad("secret_fields_bad"))
}

/// Check the fields of a new login, card or contact.
pub(super) fn prepare(kind: Kind, fields: &Value) -> Result<Prepared> {
    let f = object(fields)?;
    match kind {
        Kind::Login => login(f),
        Kind::Card => card(f),
        Kind::Contact => contact(f),
        Kind::ServiceKey | Kind::CommandKey => Err(bad("secret_kind_unsupported")),
    }
}

/// The stored payload with `patch` laid over it, checked again. A card's
/// number cannot change: to use another number, delete the card and add it again.
pub(super) fn merge(kind: Kind, old_payload: &str, patch: &Value) -> Result<Prepared> {
    let mut all: Map<String, Value> = serde_json::from_str(old_payload)?;
    for (k, v) in object(patch)? {
        if kind == Kind::Card && k == "number" && all.get(k) != Some(v) {
            return Err(bad("secret_card_locked"));
        }
        all.insert(k.clone(), v.clone());
    }
    prepare(kind, &Value::Object(all))
}

/// The values of a stored payload the output filter must hide.
pub(super) fn sensitive(kind: &str, plaintext: &str) -> Vec<String> {
    let keys: &[&str] = match kind {
        "login" => &["password", "totp"],
        "card" => &["number", "cvv"],
        _ => return Vec::new(),
    };
    let Ok(Value::Object(f)) = serde_json::from_str::<Value>(plaintext) else {
        return Vec::new();
    };
    keys.iter()
        .filter_map(|k| f.get(*k).and_then(Value::as_str))
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
