//! RFC 8291 appendix A test vector and the VAPID header's shape.

use aws_lc_rs::agreement::{ECDH_P256, PrivateKey};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

use super::*;

fn dec(s: &str) -> Vec<u8> {
    unb64(s).unwrap()
}

#[test]
fn rfc8291_vector() {
    let sender = PrivateKey::from_private_key(
        &ECDH_P256,
        &dec("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw"),
    )
    .unwrap();
    let salt: [u8; 16] = dec("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
    let ua_public = dec(
        "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
    );
    let body = encrypt_with(
        &sender,
        salt,
        &ua_public,
        &dec("BTBZMqHH6r4Tts7J_aSIgg"),
        b"When I grow up, I want to be a watermelon",
    )
    .unwrap();
    let want = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";
    assert_eq!(b64(&body), want);
}

#[test]
fn too_long_is_refused() {
    let ua = PrivateKey::generate(&ECDH_P256).unwrap();
    let public = ua.compute_public_key().unwrap();
    let big = vec![b'a'; MAX_PLAINTEXT + 1];
    assert!(encrypt(public.as_ref(), &[0; 16], &big).is_err());
    assert!(encrypt(public.as_ref(), &[0; 16], &big[..MAX_PLAINTEXT]).is_ok());
}

#[test]
fn vapid_header_verifies_with_the_public_key() {
    let (secret, public) = new_vapid().unwrap();
    let header = vapid_header(&secret, "https://push.example", 1_000).unwrap();
    let rest = header.strip_prefix("vapid t=").unwrap();
    let (jwt, k) = rest.split_once(",k=").unwrap();
    assert_eq!(k, public);
    let (signing, sig) = jwt.rsplit_once('.').unwrap();
    let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, dec(k));
    key.verify(signing.as_bytes(), &dec(sig)).unwrap();
    let (head, claims) = signing.split_once('.').unwrap();
    assert_eq!(dec(head), br#"{"typ":"JWT","alg":"ES256"}"#);
    let claims: serde_json::Value = serde_json::from_slice(&dec(claims)).unwrap();
    assert_eq!(claims["aud"], "https://push.example");
    assert_eq!(claims["exp"], 1_000 + 12 * 3600);
    assert!(claims["sub"].as_str().unwrap().starts_with("mailto:"));
}
