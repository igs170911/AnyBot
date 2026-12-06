//! The keys a release list must be signed with. The release key's private
//! half never is in the repository (it is kept by whoever makes releases,
//! `~/.config/anybot-dev/release.key` on the build computer).

/// An Ed25519 public key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(pub [u8; 32]);

/// The public key of AnyBot's releases.
pub const RELEASE: PublicKey = PublicKey(RELEASE_BYTES);

/// `7d610cb5…07bd29`, made 2026-12-06 with `sign-release --new-key`.
const RELEASE_BYTES: [u8; 32] = [
    0x7d, 0x61, 0x0c, 0xb5, 0xd1, 0x17, 0xc9, 0x7c, 0x46, 0xc3, 0x23, 0x32, 0xaf, 0xe5, 0x23, 0x7d,
    0xce, 0xab, 0xae, 0x97, 0xc3, 0x5b, 0x18, 0x0f, 0x8b, 0x63, 0x3f, 0xce, 0x78, 0x07, 0xbd, 0x29,
];

/// The seed of the test key: public on purpose, so tests, end-to-end tests
/// and a person trying updates by hand can sign a release list. Only a debug
/// build trusts it; `make release` builds never do.
pub const TEST_SEED: [u8; 32] = *b"anybot public test release key!!";

/// The test key's public half (see [`TEST_SEED`]).
pub fn test_key() -> PublicKey {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    let mut out = [0u8; 32];
    if let Ok(pair) = Ed25519KeyPair::from_seed_unchecked(&TEST_SEED) {
        out.copy_from_slice(pair.public_key().as_ref());
    }
    PublicKey(out)
}

/// The keys this build trusts: the release key, and in a debug build the test key.
pub fn trusted() -> Vec<PublicKey> {
    if cfg!(debug_assertions) {
        vec![RELEASE, test_key()]
    } else {
        vec![RELEASE]
    }
}

/// The PKCS#8 (v1) form of an Ed25519 seed, the form [`crate::sign`] takes.
pub fn pkcs8_of_seed(seed: &[u8; 32]) -> Vec<u8> {
    let mut der = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    der.extend_from_slice(seed);
    der
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_debug_build_trusts_the_release_key_and_the_public_test_key() {
        let keys = trusted();
        assert_eq!(keys[0], RELEASE);
        assert!(keys.contains(&test_key()));
        assert_ne!(test_key().0, [0; 32]);
    }

    #[test]
    fn the_test_seed_signs_what_the_test_key_checks() {
        let text = "hello";
        let sig = crate::sign(&pkcs8_of_seed(&TEST_SEED), text).unwrap();
        let s = crate::Signed {
            text: text.into(),
            sig,
        };
        // not a release, but the signature passed: the error is about the content
        assert!(matches!(
            s.open(&[test_key()]),
            Err(crate::Error::BadList(_))
        ));
    }
}
