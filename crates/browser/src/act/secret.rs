//! `type` with a saved secret: the fixed code finds the field and types the
//! value; the model never sees it (FR-sec-13 to FR-sec-17).

use anybot_store::{Kind, Use};
use anybot_tools::ToolContext;
use serde_json::{Value, json};

use super::step::{Target, locate};
use super::{Snapshot, arg, int, report};
use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;
use crate::send::{self, How};
use crate::words;

const FIND: &str = include_str!("../js/secretfield.js");
const FILL: &str = include_str!("../js/fill.js");

/// The host of `url`, lower case; empty when there is none.
fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
        .unwrap_or_default()
}

/// Whether `site` (a host or a whole address, as the user typed it) is `host` or a parent domain of it.
fn site_matches(site: &str, host: &str) -> bool {
    let site = site.trim().to_lowercase();
    let site = if site.contains("://") {
        host_of(&site)
    } else {
        host_of(&format!("https://{site}"))
    };
    !site.is_empty() && !host.is_empty() && (host == site || host.ends_with(&format!(".{site}")))
}

/// Whether a card may be typed into `url`: https, or a page on this machine.
fn card_ok(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    u.scheme() == "https" || matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

/// The fields each kind of secret has.
fn fields_of(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Login => &["username", "password", "otp"],
        Kind::Card => &["number", "expiry", "cvv", "holder"],
        _ => &["name", "phone", "email", "address"],
    }
}

/// The field to fill: the one `args` names (`id`, `text`), else the one the fixed finder picks for `field`.
async fn field_of(page: &Page, args: &Value, field: &str) -> Result<Target> {
    if int(args, "id").is_some() || arg(args, "text").is_some() {
        return locate(page, args).await;
    }
    let found = page.script(FIND, &json!({ "field": field })).await?;
    let n = found.get("id").and_then(Value::as_u64);
    locate(page, &json!({ "id": n }))
        .await
        .map_err(|_| Error::Other(words::FILL_NO_FIELD.to_owned()))
}

/// Fill one field of the saved secret `args.secret` into the page.
pub async fn fill(
    browser: &Browser,
    page: &Page,
    args: &Value,
    ctx: &ToolContext,
) -> Result<String> {
    let vault = browser
        .vault()
        .ok_or_else(|| Error::Other(words::NO_VAULT.to_owned()))?;
    let db = browser.db();
    let id = i64::try_from(int(args, "secret").unwrap_or(0)).unwrap_or(0);
    let info = vault
        .secret_info(db, id)
        .await
        .map_err(|e| Error::Store(e.to_string()))?
        .ok_or_else(|| Error::Other(words::no_such_secret(id)))?;
    let kind = Kind::parse(&info.kind)
        .filter(|k| k.is_structured())
        .ok_or_else(|| Error::Other(words::not_fillable(&info.name)))?;
    let field = arg(args, "field").unwrap_or(if kind == Kind::Login { "password" } else { "" });
    if field.is_empty() {
        return Err(Error::Other(words::FILL_NEED_FIELD.to_owned()));
    }
    if !fields_of(kind).contains(&field) {
        return Err(Error::Other(words::bad_fill_field(field)));
    }
    // the tab's own address, never one the model says (FR-sec-15)
    let (url, _) = page.url_title().await;
    let host = host_of(&url);
    if kind == Kind::Card && !card_ok(&url) {
        return Err(Error::Other(words::FILL_CARD_HTTPS.to_owned()));
    }
    let listed = info.meta["sites"].as_array().is_some_and(|a| {
        a.iter()
            .filter_map(Value::as_str)
            .any(|s| site_matches(s, &host))
    });
    page.ask_fill(id, kind.as_str(), listed, &url)
        .await
        .map_err(|why| Error::Other(words::fill_refused(&why)))?;
    if host_of(&page.url_title().await.0) != host {
        return Err(Error::Other(words::FILL_URL_CHANGED.to_owned()));
    }
    let target = field_of(page, args, field).await?;
    if !target.editable {
        return Err(Error::Other(words::not_editable(&target.label)));
    }
    let purpose = format!("browser fill {field} at {host}");
    let using = Use {
        bot_id: ctx.bot_id,
        purpose: &purpose,
        approved_by: "gate",
    };
    let fill = vault
        .reveal_fields_for_bot(db, id, using)
        .await
        .map_err(|e| Error::Store(e.to_string()))?;
    let value = fill
        .value(field)
        .ok_or_else(|| Error::Other(words::FILL_NO_VALUE.to_owned()))?;
    let before = Snapshot::of(page).await;
    page.script(FILL, &json!({ "id": target.id, "clear": true }))
        .await?;
    page.cmd("Input.insertText", json!({ "text": value }))
        .await?;
    // from here on this tab takes no eval, even if the rest fails (FR-sec-17)
    page.state().mark_secret();
    let mut sending = None;
    if args.get("submit").and_then(Value::as_bool) == Some(true) {
        // a form that sends something is asked about like any other send (FR-br-16)
        sending = send::before(browser, page, ctx, How::Enter, &target.label).await?;
        super::step::press_enter(page).await?;
    }
    let out = report(page, &before).await;
    let said = format!(
        "{}\n{out}",
        words::secret_filled(&info.name, field, &target.label)
    );
    super::step::finish(browser, page, sending, said).await
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-sec-15
    #[test]
    fn a_site_matches_its_own_host_and_subdomains_only() {
        assert!(site_matches("threads.net", "threads.net"));
        assert!(site_matches("https://threads.net/login", "www.threads.net"));
        assert!(!site_matches("threads.net", "threads.net.evil.com"));
        assert!(!site_matches("threads.net", "notthreads.net"));
        assert!(!site_matches("", "threads.net"));
    }

    // FR-sec-16
    #[test]
    fn a_card_goes_into_https_or_this_machine_only() {
        assert!(card_ok("https://shop.example/pay"));
        assert!(card_ok("http://localhost:3000/pay"));
        assert!(card_ok("http://127.0.0.1:8080/"));
        assert!(!card_ok("http://shop.example/pay"));
        assert!(!card_ok("about:blank"));
    }
}
