//! The two crypto steps of Web Push: message encryption (RFC 8291, aes128gcm) and the VAPID JWT (RFC 8292).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes128Gcm, Nonce};
use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use sha2::Sha256;

/// Record size announced in the header; one record carries the whole message.
const RECORD_SIZE: u32 = 4096;
/// Most plaintext bytes one record holds (4096 - header 86 - padding byte 1 - tag 16).
pub(crate) const MAX_PLAINTEXT: usize = 3993;
/// The contact the push services get with every request.
const SUBJECT: &str = "mailto:anybot@example.com";

/// Why a message could not be prepared.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CryptoError {
    #[error("bad key format")]
    BadKey,
    #[error("encryption failed")]
    Failed,
}

/// base64url without padding.
pub(crate) fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Decode base64url; padding and the standard alphabet are accepted too.
pub(crate) fn unb64(text: &str) -> Option<Vec<u8>> {
    let t = text
        .trim()
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_");
    URL_SAFE_NO_PAD.decode(t).ok()
}

/// The sealed form of a VAPID key pair: PKCS#8 as standard base64.
pub(crate) fn pkcs8_to_text(der: &[u8]) -> String {
    STANDARD.encode(der)
}

/// A new VAPID key pair: (PKCS#8 text to seal, public key base64url).
pub(crate) fn new_vapid() -> Result<(String, String), CryptoError> {
    let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
        .map_err(|_| CryptoError::Failed)?;
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, der.as_ref())
        .map_err(|_| CryptoError::BadKey)?;
    Ok((pkcs8_to_text(der.as_ref()), b64(pair.public_key().as_ref())))
}

/// Encrypt `plaintext` for a browser with public key `ua_public` and secret `auth`.
pub(crate) fn encrypt(
    ua_public: &[u8],
    auth: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let rng = SystemRandom::new();
    let mut salt = [0u8; 16];
    rng.fill(&mut salt).map_err(|_| CryptoError::Failed)?;
    let key = PrivateKey::generate(&ECDH_P256).map_err(|_| CryptoError::Failed)?;
    encrypt_with(&key, salt, ua_public, auth, plaintext)
}

/// [`encrypt`] with the sender's key and the salt given (the RFC's test vector fixes them).
pub(crate) fn encrypt_with(
    sender: &PrivateKey,
    salt: [u8; 16],
    ua_public: &[u8],
    auth: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if plaintext.len() > MAX_PLAINTEXT {
        return Err(CryptoError::Failed);
    }
    let as_public = sender
        .compute_public_key()
        .map_err(|_| CryptoError::Failed)?;
    let as_public = as_public.as_ref();
    let ecdh = agreement::agree(
        sender,
        UnparsedPublicKey::new(&ECDH_P256, ua_public),
        CryptoError::BadKey,
        |s| Ok(s.to_vec()),
    )?;
    let (cek, nonce) = derive(&ecdh, auth, &salt, ua_public, as_public)?;
    let mut record = plaintext.to_vec();
    record.push(2);
    let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|_| CryptoError::Failed)?;
    let sealed = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &record,
                aad: b"",
            },
        )
        .map_err(|_| CryptoError::Failed)?;
    let mut body = Vec::with_capacity(86 + sealed.len());
    body.extend_from_slice(&salt);
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(u8::try_from(as_public.len()).map_err(|_| CryptoError::Failed)?);
    body.extend_from_slice(as_public);
    body.extend_from_slice(&sealed);
    Ok(body)
}

/// The content key and nonce (RFC 8291 section 3.3 and RFC 8188).
fn derive(
    ecdh: &[u8],
    auth: &[u8],
    salt: &[u8],
    ua_public: &[u8],
    as_public: &[u8],
) -> Result<([u8; 16], [u8; 12]), CryptoError> {
    let mut info = b"WebPush: info\0".to_vec();
    info.extend_from_slice(ua_public);
    info.extend_from_slice(as_public);
    let mut ikm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(auth), ecdh)
        .expand(&info, &mut ikm)
        .map_err(|_| CryptoError::Failed)?;
    let prk = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut cek = [0u8; 16];
    let mut nonce = [0u8; 12];
    prk.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
        .map_err(|_| CryptoError::Failed)?;
    prk.expand(b"Content-Encoding: nonce\0", &mut nonce)
        .map_err(|_| CryptoError::Failed)?;
    Ok((cek, nonce))
}

/// The `Authorization` header value for a push to `audience` (the endpoint's origin).
pub(crate) fn vapid_header(
    pkcs8_text: &str,
    audience: &str,
    now_secs: u64,
) -> Result<String, CryptoError> {
    let der = STANDARD
        .decode(pkcs8_text)
        .map_err(|_| CryptoError::BadKey)?;
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der)
        .map_err(|_| CryptoError::BadKey)?;
    let claims = serde_json::json!({
        "aud": audience,
        "exp": now_secs + 12 * 3600,
        "sub": SUBJECT,
    });
    let head = b64(br#"{"typ":"JWT","alg":"ES256"}"#);
    let signing = format!("{head}.{}", b64(claims.to_string().as_bytes()));
    let sig = pair
        .sign(&SystemRandom::new(), signing.as_bytes())
        .map_err(|_| CryptoError::Failed)?;
    Ok(format!(
        "vapid t={signing}.{},k={}",
        b64(sig.as_ref()),
        b64(pair.public_key().as_ref())
    ))
}

#[cfg(test)]
mod tests;
