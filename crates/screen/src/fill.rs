//! `type` with a saved secret on the screen: the address the browser in front shows is checked against the login's
//! sites, the gate is asked (every time, with a warning, when the address cannot be read or is not listed), and the
//! value is typed without the model ever seeing it (FR-sec-13 to FR-sec-15, as the browser tool does).

use anybot_store::Kind;
use anybot_tools::ToolContext;
use serde_json::Value;

use crate::act::{aim, facts, has_target, one_line, send, text};
use crate::backend::{Act, Shot};
use crate::screen::Screen;
use crate::words;

/// Programs whose address bar is read; in any other program the address is unknown.
const BROWSERS: &[&str] = &[
    "chrome", "chromium", "firefox", "edge", "brave", "safari", "vivaldi", "opera",
];

/// The host of an address as a browser shows it (`instagram.com/accounts`, `https://…`), lower case; empty when none.
pub(crate) fn host_of(address: &str) -> String {
    let rest = address.trim();
    let rest = rest.split_once("://").map_or(rest, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or("").to_lowercase();
    if host.contains('.') || host == "localhost" {
        host
    } else {
        String::new()
    }
}

/// Whether `site` (a host or a whole address, as the user typed it) is `host` or a parent domain of it. A leading
/// `www.` counts for nothing on either side: Chrome leaves it out of its address bar.
pub(crate) fn site_matches(site: &str, host: &str) -> bool {
    let site = host_of(site);
    let site = site.strip_prefix("www.").unwrap_or(&site);
    let host = host.strip_prefix("www.").unwrap_or(host);
    !site.is_empty() && !host.is_empty() && (host == site || host.ends_with(&format!(".{site}")))
}

/// The address the browser in front shows: the value of its address bar, the one nearest the top (a page's own
/// field sits below the browser's bar). Empty when the program is not a browser or the bar cannot be read.
pub(crate) fn address(shot: &Shot) -> String {
    let program = shot.front.program.to_lowercase();
    if !BROWSERS.iter().any(|b| program.contains(b)) {
        return String::new();
    }
    let bar = |name: &str| {
        let n = name.to_lowercase();
        words::ADDRESS_BAR.iter().any(|w| n.contains(w))
    };
    shot.elements
        .iter()
        .filter(|e| e.app == shot.front.program && bar(&e.name) && !e.value.trim().is_empty())
        .min_by_key(|e| e.rect.y)
        .map(|e| e.value.trim().to_owned())
        .unwrap_or_default()
}

/// The fields each kind of secret has.
fn fields_of(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Login => &["username", "password", "otp"],
        Kind::Card => &["number", "expiry", "cvv", "holder"],
        _ => &["name", "phone", "email", "address"],
    }
}

/// Type one field of the saved secret `args.secret` into the field `args` points at.
pub(crate) async fn fill(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let fills = s.fills().ok_or(words::NO_VAULT)?;
    let id = args.get("secret").and_then(Value::as_i64).unwrap_or(0);
    let info = fills
        .info(ctx, id)
        .await?
        .ok_or_else(|| words::no_such_secret(id))?;
    let kind = Kind::parse(&info.kind)
        .filter(|k| k.is_structured())
        .ok_or_else(|| words::not_fillable(&info.name))?;
    let field = text(args, "field").unwrap_or(if kind == Kind::Login { "password" } else { "" });
    if !fields_of(kind).contains(&field) {
        return Err(words::bad_fill_field(field));
    }
    if !has_target(args) {
        return Err(words::FILL_NEED_TARGET.to_owned());
    }
    let (seen, hit, _) = aim(s, ctx, args, false).await?;
    if seen.captcha.is_some()
        && hit
            .el
            .as_ref()
            .is_some_and(|e| crate::captcha::is_code_field(&e.el))
    {
        return Err(words::CAPTCHA_NO_TYPE.to_owned());
    }
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    // the address the screen shows, never one the model says (FR-sec-15)
    let shown = address(&seen.shot);
    let host = host_of(&shown);
    let listed = info.sites.iter().any(|site| site_matches(site, &host));
    s.ask_fill(ctx, id, kind.as_str(), listed, &shown).await?;
    let purpose = if host.is_empty() {
        format!("screen fill {field} in {}", seen.shot.front.program)
    } else {
        format!("screen fill {field} at {host}")
    };
    let value = fills
        .reveal(ctx, id, field, &purpose)
        .await?
        .ok_or(words::FILL_NO_VALUE)?;
    let what = hit.describe();
    let replace = hit.el.as_ref().is_some_and(|e| one_line(&e.el));
    send(
        s,
        Act::Type {
            text: value,
            into: hit.el.map(|e| e.el),
            replace,
        },
    )
    .await?;
    Ok(words::done(&words::secret_filled(&info.name, field, &what)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{App, Element, Rect};
    use crate::frame::Frame;

    fn bar(app: &str, name: &str, value: &str, y: i32) -> Element {
        Element {
            key: format!("{name}{y}"),
            role: "entry".to_owned(),
            name: name.to_owned(),
            value: value.to_owned(),
            rect: Rect {
                x: 0,
                y,
                w: 100,
                h: 20,
            },
            app: app.to_owned(),
            states: Vec::new(),
            whole: String::new(),
        }
    }

    fn shot(program: &str, elements: Vec<Element>) -> Shot {
        Shot {
            frame: Frame::new(4, 4, [0, 0, 0, 255]),
            elements,
            front: App {
                program: program.to_owned(),
                title: String::new(),
            },
        }
    }

    // FR-sec-15
    #[test]
    fn the_host_is_read_from_what_a_browser_shows() {
        assert_eq!(host_of("instagram.com/accounts/login/"), "instagram.com");
        assert_eq!(
            host_of("https://www.Instagram.com/x?y#z"),
            "www.instagram.com"
        );
        assert_eq!(host_of("https://instagram.com@evil.com/"), "evil.com");
        assert_eq!(host_of("http://localhost:3000/"), "localhost");
        assert_eq!(host_of("search words"), "");
        assert_eq!(host_of(""), "");
    }

    // FR-sec-15
    #[test]
    fn a_site_matches_its_own_host_and_subdomains_only() {
        assert!(site_matches(
            "https://www.instagram.com",
            "www.instagram.com"
        ));
        assert!(site_matches("instagram.com", "www.instagram.com"));
        // Chrome shows instagram.com for www.instagram.com
        assert!(site_matches("https://www.instagram.com", "instagram.com"));
        assert!(!site_matches("https://www.instagram.com", "evil.com"));
        assert!(!site_matches("instagram.com", "instagram.com.evil.com"));
        assert!(!site_matches("instagram.com", "notinstagram.com"));
        assert!(!site_matches("", "instagram.com"));
        assert!(!site_matches("instagram.com", ""));
    }

    #[test]
    fn the_address_is_the_browsers_own_bar_nearest_the_top() {
        let page_fake = bar("Google-chrome", "Address", "instagram.com", 400);
        let real = bar(
            "Google-chrome",
            "Address and search bar",
            "evil.com/login",
            60,
        );
        let s = shot("Google-chrome", vec![page_fake, real]);
        assert_eq!(address(&s), "evil.com/login");
        // an empty bar, or no bar, is no address
        let empty = bar("Google-chrome", "Address and search bar", " ", 60);
        assert_eq!(address(&shot("Google-chrome", vec![empty])), "");
        // a program that is not a browser has no address, whatever its fields say
        let other = bar("Gedit", "Location", "instagram.com", 10);
        assert_eq!(address(&shot("Gedit", vec![other])), "");
        // a field of another program is not this browser's bar
        let elsewhere = bar("Firefox", "Address", "instagram.com", 10);
        assert_eq!(address(&shot("Google-chrome", vec![elsewhere])), "");
    }
}
