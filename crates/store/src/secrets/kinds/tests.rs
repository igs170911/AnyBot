//! Per-kind validation: Luhn, card brands, the site limit, the locked card number.

use serde_json::json;

use super::*;

fn code_of(e: Error) -> String {
    match e {
        Error::BadSecret(coded) => coded,
        other => format!("{other:?}"),
    }
}

// FR-sec-6
#[test]
fn luhn_and_brands() {
    assert!(luhn("4242424242424242"));
    assert!(luhn("378282246310005"));
    assert!(!luhn("4242424242424241"));
    assert!(!luhn(""));
    assert!(!luhn("42x2"));
    for (n, b) in [
        ("4242424242424242", "visa"),
        ("5555555555554444", "mastercard"),
        ("2223003122003222", "mastercard"),
        ("378282246310005", "amex"),
        ("6011111111111117", "discover"),
        ("3530111333300000", "jcb"),
        ("30569309025904", "diners"),
        ("9999999999999995", "card"),
    ] {
        assert_eq!(brand_of(n), b, "{n}");
    }
}

#[test]
fn login_rules() {
    let ok = json!({"sites": ["https://a.com", " "], "username": "me", "password": "pw", "totp": "gezd gnbv"});
    let p = prepare(Kind::Login, &ok).unwrap();
    let meta: Value = serde_json::from_str(&p.meta).unwrap();
    assert_eq!(meta["sites"], json!(["https://a.com"]));
    assert_eq!(meta["has_totp"], true);
    assert!(!p.meta.contains("pw") && !p.meta.contains("GEZD"));
    let many: Vec<String> = (0..11).map(|i| format!("https://s{i}.com")).collect();
    let e = prepare(Kind::Login, &json!({"sites": many, "password": "x"}));
    assert!(code_of(e.err().unwrap()).contains("secret_sites_many"));
    let ten: Vec<String> = (0..10).map(|i| format!("https://s{i}.com")).collect();
    assert!(prepare(Kind::Login, &json!({"sites": ten, "password": "x"})).is_ok());
    for (bad, want) in [
        (json!({"password": ""}), "secret_login_password"),
        (json!({"password": "x", "totp": "no!"}), "secret_totp_bad"),
    ] {
        assert!(code_of(prepare(Kind::Login, &bad).err().unwrap()).contains(want));
    }
}

// FR-sec-6
#[test]
fn card_rules_and_locked_number() {
    let ok = json!({"number": "4242 4242 4242 4242", "expiry": "1/9", "cvv": "123"});
    assert!(
        prepare(Kind::Card, &ok).is_err(),
        "single digits are not an expiry"
    );
    let ok = json!({"number": "4242 4242 4242 4242", "expiry": "12/2029", "cvv": "123", "holder": "A B"});
    let p = prepare(Kind::Card, &ok).unwrap();
    let meta: Value = serde_json::from_str(&p.meta).unwrap();
    assert_eq!(
        (
            meta["brand"].as_str(),
            meta["last4"].as_str(),
            meta["expiry"].as_str()
        ),
        (Some("visa"), Some("4242"), Some("12/29"))
    );
    assert!(!p.meta.contains("4242424242") && !p.meta.contains("123\""));
    for (bad, want) in [
        (
            json!({"number": "4242424242424241", "expiry": "12/29"}),
            "secret_card_luhn",
        ),
        (
            json!({"number": "42", "expiry": "12/29"}),
            "secret_card_number",
        ),
        (
            json!({"number": "4242424242424242", "expiry": "13/29"}),
            "secret_card_expiry",
        ),
        (
            json!({"number": "4242424242424242", "expiry": "12/29", "cvv": "12"}),
            "secret_card_cvv",
        ),
    ] {
        assert!(
            code_of(prepare(Kind::Card, &bad).err().unwrap()).contains(want),
            "{want}"
        );
    }
    // Other fields can change, the number cannot.
    let changed = merge(
        Kind::Card,
        &p.payload,
        &json!({"holder": "C D", "number": "4242424242424242"}),
    );
    assert!(changed.unwrap().payload.contains("C D"));
    let e = merge(
        Kind::Card,
        &p.payload,
        &json!({"number": "5555555555554444"}),
    );
    assert!(code_of(e.err().unwrap()).contains("secret_card_locked"));
}

// FR-sec-7
#[test]
fn contact_rules() {
    assert!(prepare(Kind::Contact, &json!({"name": " "})).is_err());
    assert!(prepare(Kind::Contact, &json!({"email": "nope"})).is_err());
    assert!(prepare(Kind::Contact, &json!({"phone": "call me"})).is_err());
    assert!(
        prepare(
            Kind::Contact,
            &json!({"name": "A", "phone": "+886 (2) 123-456", "email": "a@b.c"})
        )
        .is_ok()
    );
    assert!(prepare(Kind::ServiceKey, &json!({})).is_err());
    assert!(prepare(Kind::Login, &json!("text")).is_err());
}

#[test]
fn only_secret_leaves_are_filtered() {
    let p = prepare(
        Kind::Login,
        &json!({"username": "me", "password": "hunter2!", "totp": "GEZDGNBV"}),
    )
    .unwrap();
    assert_eq!(sensitive("login", &p.payload), vec!["hunter2!", "GEZDGNBV"]);
    assert!(sensitive("contact", "{}").is_empty());
    assert!(sensitive("service_key", "sk-1").is_empty());
}
