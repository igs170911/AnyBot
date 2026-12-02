//! CSV import of logins (FR-sec-21): 1Password, Chrome, Edge, Safari, Firefox, Bitwarden, LastPass.
//!
//! All of them are a header row plus one login per line; the columns are
//! found by name. A preview lists each line as `ok`, `exists` or `error`;
//! importing adds the `ok` ones.

use anybot_store::{Kind, NewSecret, check_fields};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use super::csv;
use crate::error::ApiError;
use crate::state::AppState;

/// Most lines one import takes.
const MAX_ROWS: usize = 2000;

const NAME: &[&str] = &["name", "title"];
const URL: &[&str] = &["url", "login_uri", "web site", "website", "login uri"];
const USER: &[&str] = &["username", "login_username", "login name", "user"];
const PASS: &[&str] = &["password", "login_password"];
const TOTP: &[&str] = &["otpauth", "login_totp", "totp", "otp"];

#[derive(Deserialize)]
pub struct Body {
    csv: String,
    /// `false` only lists; `true` adds the lines that can be imported.
    #[serde(default)]
    commit: bool,
}

struct Line {
    name: String,
    fields: Value,
}

fn column(header: &[String], names: &[&str]) -> Option<usize> {
    header
        .iter()
        .position(|h| names.contains(&h.trim().to_lowercase().as_str()))
}

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or("").to_owned()
}

/// The login lines of a CSV; lines that are not logins (Bitwarden notes, cards) are skipped.
fn lines(rows: &[Vec<String>]) -> Vec<Line> {
    let Some((header, body)) = rows.split_first() else {
        return Vec::new();
    };
    let at = |names| column(header, names);
    let (name, url, user, pass, totp) = (at(NAME), at(URL), at(USER), at(PASS), at(TOTP));
    let kind = column(header, &["type"]);
    let get = |row: &[String], col: Option<usize>| {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_owned())
            .unwrap_or_default()
    };
    body.iter()
        .filter(|row| kind.is_none_or(|k| get(row, Some(k)).eq_ignore_ascii_case("login")))
        .map(|row| {
            let (site, username) = (get(row, url), get(row, user));
            let title = get(row, name);
            let name = [title, host_of(&site), username.clone()]
                .into_iter()
                .find(|n| !n.is_empty())
                .unwrap_or_default();
            // Bitwarden writes several addresses on separate lines.
            let sites: Vec<&str> = site.lines().filter(|s| !s.trim().is_empty()).collect();
            let fields = json!({
                "sites": sites, "username": username,
                "password": row.get(pass.unwrap_or(usize::MAX)).cloned().unwrap_or_default(),
                "totp": get(row, totp),
            });
            Line { name, fields }
        })
        .collect()
}

fn code_of(e: &anybot_store::Error) -> String {
    match e {
        anybot_store::Error::BadSecret(coded) => anybot_core::decode(coded)
            .map(|(c, _)| c)
            .unwrap_or_default(),
        _ => "secret_fields_bad".to_owned(),
    }
}

pub async fn import(
    State(state): State<AppState>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    let rows = csv::parse(&body.csv);
    let parsed = lines(&rows);
    if parsed.is_empty() {
        return Err(ApiError::bad("secret_import_empty"));
    }
    if parsed.len() > MAX_ROWS {
        return Err(ApiError::bad("secret_import_many"));
    }
    let (db, vault) = (state.db(), state.vault());
    let have = vault.list_secrets(db).await?;
    let mut seen: Vec<(String, String)> = have
        .iter()
        .filter(|s| s.kind == "login")
        .map(|s| {
            (
                s.name.clone(),
                s.meta["username"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    let (mut out, mut imported) = (Vec::new(), 0);
    for (i, l) in parsed.into_iter().enumerate() {
        let user = l.fields["username"].as_str().unwrap_or("").to_owned();
        let key = (l.name.clone(), user.clone());
        let mut status = "ok";
        let mut code = String::new();
        if let Err(e) = check_fields(Kind::Login, &l.fields) {
            (status, code) = ("error", code_of(&e));
        } else if l.name.chars().count() > 40 || l.name.contains(['{', '}']) {
            (status, code) = ("error", "secret_name_long".to_owned());
        } else if seen.contains(&key) {
            status = "exists";
        } else if body.commit {
            let new = NewSecret {
                kind: Kind::Login,
                name: l.name.clone(),
                env_name: None,
                hint: String::new(),
                bots: Vec::new(),
                value: l.fields.to_string(),
            };
            match vault.add_secret(db, new).await {
                Ok(_) => imported += 1,
                Err(e) => (status, code) = ("error", code_of(&e)),
            }
        }
        if status == "ok" {
            seen.push(key);
        }
        let site = l.fields["sites"][0].as_str().unwrap_or("");
        out.push(json!({
            "line": i + 2, "name": l.name, "site": site, "username": user,
            "status": status, "code": code,
        }));
    }
    Ok(Json(json!({ "rows": out, "imported": imported })))
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
