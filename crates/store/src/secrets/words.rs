//! The mask written where a secret's value was. It goes to the model and into
//! the step output alike, so it is not interface text (`scripts/check-i18n.mjs` skips it).

/// The mask put in place of a secret: `●●●（秘密：名稱）`.
pub fn mask(name: &str) -> String {
    format!("●●●（秘密：{name}）")
}
