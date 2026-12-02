//! What every secret must satisfy before it is stored: name, variable name, value.

use crate::error::{Error, Result};

pub(super) fn check_name(name: &str) -> Result<()> {
    let bad = |code: &str| Err(Error::bad_secret(code, &[]));
    let n = name.chars().count();
    if name.trim() != name || n == 0 {
        return bad("secret_name_empty");
    }
    if n > 40 {
        return bad("secret_name_long");
    }
    if name.contains(['{', '}']) {
        return bad("secret_name_braces");
    }
    Ok(())
}

pub(super) fn check_env(env: &str) -> Result<()> {
    let ok = env
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && env.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok && env.len() <= 64 {
        Ok(())
    } else {
        Err(Error::bad_secret("secret_env_bad", &[]))
    }
}

pub(super) fn check_value(value: &str) -> Result<()> {
    if value.is_empty() {
        return Err(Error::bad_secret("secret_value_empty", &[]));
    }
    Ok(())
}

pub(super) fn taken(e: rusqlite::Error) -> Error {
    match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Error::bad_secret("secret_name_taken", &[])
        }
        other => other.into(),
    }
}
