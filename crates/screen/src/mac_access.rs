//! The two macOS permissions the screen needs (Accessibility, Screen Recording): which are
//! missing, asking macOS to show its own request (which also puts the app in the list), opening
//! System Settings at the page with the switch, and the name of the app the switch belongs to.

use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::backend::NotReady;

/// A permission only the user can give, in System Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Seeing the elements of other apps and pressing them.
    Accessibility,
    /// Seeing the pixels of the screen.
    ScreenRecording,
}

const BOTH: [Access; 2] = [Access::Accessibility, Access::ScreenRecording];

impl Access {
    /// The name in the driver's answer and in the `missing` of `mac_permission`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::ScreenRecording => "screen_recording",
        }
    }

    /// The System Settings page with this permission's switches (macOS 27 calls them
    /// 「裝置控制和資料取用」 and 「螢幕與系統錄音」; the address is the same as before).
    pub fn page(self) -> &'static str {
        match self {
            Self::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::ScreenRecording => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
        }
    }
}

/// The permissions the driver's `check_permissions` answer says are not given.
pub(crate) fn missing_in(data: &Value) -> Vec<Access> {
    BOTH.into_iter()
        .filter(|a| data.get(a.key()) == Some(&Value::Bool(false)))
        .collect()
}

/// The permissions named in the `missing` of a `mac_permission` reason.
fn named(params: &Value) -> Vec<Access> {
    let listed = params.get("missing").and_then(Value::as_array);
    BOTH.into_iter()
        .filter(|a| listed.is_some_and(|l| l.iter().any(|k| k.as_str() == Some(a.key()))))
        .collect()
}

/// `mac_permission` with what is missing and the app whose switches they are (empty when no
/// app was found); `None` when nothing is missing.
pub(crate) fn reason(missing: &[Access], app: Option<&str>) -> Option<NotReady> {
    if missing.is_empty() {
        return None;
    }
    let keys: Vec<&str> = missing.iter().map(|a| a.key()).collect();
    Some(NotReady::with(
        "mac_permission",
        json!({"missing": keys, "app": app.unwrap_or("")}),
    ))
}

/// The app a program at `exe` belongs to: the outermost `X.app` of a path that runs an app's
/// own program (`X.app/Contents/MacOS/…`), as `X`.
pub(crate) fn app_of(exe: &str) -> Option<String> {
    if !exe.contains(".app/Contents/MacOS/") {
        return None;
    }
    let end = exe.find(".app/")?;
    let start = exe[..end].rfind('/').map_or(0, |i| i + 1);
    Some(exe[start..end].to_owned())
}

/// Going up from `pid` through the parents in `table` (`pid ppid program` lines of `ps`), the
/// first app: macOS counts a program's permissions to the app that started it.
pub(crate) fn app_up(table: &str, pid: u32) -> Option<String> {
    let rows: Vec<(u32, u32, &str)> = table
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let p = parts.next()?.parse().ok()?;
            let pp = parts.next()?.parse().ok()?;
            let rest = line.trim_start();
            let rest = rest[rest.find(char::is_whitespace)?..].trim_start();
            let exe = rest[rest.find(char::is_whitespace)?..].trim_start();
            Some((p, pp, exe))
        })
        .collect();
    let mut at = pid;
    for _ in 0..32 {
        let &(_, parent, exe) = rows.iter().find(|r| r.0 == at)?;
        if let Some(app) = app_of(exe) {
            return Some(app);
        }
        if parent <= 1 {
            return None;
        }
        at = parent;
    }
    None
}

/// The app whose switches the user turns on for this program, found once.
pub fn app_name() -> Option<String> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        let out = std::process::Command::new("/bin/ps")
            .args(["-A", "-o", "pid=,ppid=,comm="])
            .output()
            .ok()?;
        app_up(&String::from_utf8_lossy(&out.stdout), std::process::id())
    })
    .clone()
}

/// Whether this program has `access`, as macOS says it.
#[cfg(target_os = "macos")]
fn given(access: Access) -> bool {
    match access {
        Access::Accessibility => {
            macos_accessibility_client::accessibility::application_is_trusted()
        }
        Access::ScreenRecording => scap::has_permission(),
    }
}

/// Elsewhere nothing has to be switched on.
#[cfg(not(target_os = "macos"))]
fn given(_: Access) -> bool {
    true
}

/// Ask macOS to show its own request for `access`: a window naming the app with a button to
/// the switch, and the app put in the list with its switch off.
#[cfg(target_os = "macos")]
fn request(access: Access) {
    // what they answer is whether it is given now, which is asked again later anyway
    let _ = match access {
        Access::Accessibility => {
            macos_accessibility_client::accessibility::application_is_trusted_with_prompt()
        }
        Access::ScreenRecording => scap::request_permission(),
    };
}

#[cfg(not(target_os = "macos"))]
fn request(_: Access) {}

/// The permissions this program does not have.
pub fn missing_here() -> Vec<Access> {
    BOTH.into_iter().filter(|a| !given(*a)).collect()
}

/// Ask macOS to show its own request for each of `missing`.
pub fn ask(missing: &[Access]) {
    for a in missing {
        request(*a);
    }
}

/// Open System Settings on this Mac at the page with `access`'s switch.
pub fn open_page(access: Access) -> std::io::Result<()> {
    std::process::Command::new("/usr/bin/open")
        .arg(access.page())
        .spawn()
        .map(drop)
}

/// What to do for a `mac_permission` reason: ask again for what it names, open the first page.
fn to_show(params: &Value) -> Option<(Vec<Access>, Access)> {
    let missing = named(params);
    let first = *missing.first()?;
    Some((missing, first))
}

/// For a `mac_permission` reason the user asked to fix (only on a Mac): ask macOS again and
/// open the page of the first missing switch. Says which page it opened.
pub(crate) fn show(params: &Value) -> Option<Access> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let (missing, first) = to_show(params)?;
    ask(&missing);
    open_page(first).ok()?;
    Some(first)
}

/// When the program starts: ask macOS to show its request for each permission the screen
/// needs and does not have yet, without waiting for the answer. Returns what was missing.
pub fn ask_at_start() -> Vec<Access> {
    let missing = missing_here();
    if !missing.is_empty() {
        let asked = missing.clone();
        std::thread::spawn(move || ask(&asked));
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-scr-24
    #[test]
    fn the_driver_answer_gives_what_is_missing_and_the_reason_names_the_app() {
        let data = json!({"accessibility": false, "screen_recording": false});
        let missing = missing_in(&data);
        assert_eq!(missing, BOTH);
        let why = reason(&missing, Some("AnyBot")).unwrap();
        assert_eq!(why.code, "mac_permission");
        assert_eq!(
            why.params,
            json!({"missing": ["accessibility", "screen_recording"], "app": "AnyBot"})
        );
        assert_eq!(named(&why.params), BOTH);
        let only = missing_in(&json!({"accessibility": true, "screen_recording": false}));
        assert_eq!(only, [Access::ScreenRecording]);
        assert!(reason(&[], Some("AnyBot")).is_none());
        assert!(missing_in(&json!({})).is_empty());
        assert_eq!(reason(&only, None).unwrap().params["app"], "");
    }

    #[test]
    fn each_permission_opens_its_own_settings_page_and_the_first_missing_one_is_shown() {
        assert!(
            Access::Accessibility
                .page()
                .ends_with("?Privacy_Accessibility")
        );
        assert!(
            Access::ScreenRecording
                .page()
                .ends_with("?Privacy_ScreenCapture")
        );
        let both = json!({"missing": ["accessibility", "screen_recording"], "app": "AnyBot"});
        assert_eq!(to_show(&both), Some((BOTH.to_vec(), Access::Accessibility)));
        let one = json!({"missing": ["screen_recording"]});
        assert_eq!(
            to_show(&one),
            Some((vec![Access::ScreenRecording], Access::ScreenRecording))
        );
        assert_eq!(to_show(&json!({"missing": []})), None);
        assert_eq!(to_show(&Value::Null), None);
    }

    // a Mac would really ask and open System Settings: only elsewhere, where nothing happens
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn elsewhere_nothing_is_missing_asked_or_opened() {
        assert!(missing_here().is_empty());
        assert!(ask_at_start().is_empty());
        ask(&BOTH);
        assert_eq!(show(&json!({"missing": ["accessibility"]})), None);
        assert_eq!(app_name(), app_name());
    }

    #[test]
    fn the_app_is_the_outermost_bundle_whose_own_program_runs() {
        let host = "/Applications/AnyBot.app/Contents/MacOS/anybot-host";
        assert_eq!(app_of(host).as_deref(), Some("AnyBot"));
        let hand = "/Users/me/hand data/AnyBot Hand.app/Contents/MacOS/anybot";
        assert_eq!(app_of(hand).as_deref(), Some("AnyBot Hand"));
        let helper =
            "/Applications/Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper";
        assert_eq!(app_of(helper).as_deref(), Some("Code"));
        // a tool kept inside an app is not that app's own program
        assert_eq!(
            app_of("/Applications/Xcode.app/Contents/Developer/usr/bin/make"),
            None
        );
        assert_eq!(app_of("target/debug/anybot"), None);
    }

    #[test]
    fn going_up_the_parents_finds_the_app_that_started_the_program() {
        let table = "    1     0 /sbin/launchd\n\
                     71226     1 /Applications/Ghostty.app/Contents/MacOS/ghostty\n\
                     3448 71226 -/bin/zsh\n\
                     25615  3448 /Applications/Xcode.app/Contents/Developer/usr/bin/make\n\
                     25702 25615 target/debug/anybot\n\
                     26276     1 /Applications/AnyBot.app/Contents/MacOS/anybot-desktop\n\
                     26300 26276 /Applications/AnyBot.app/Contents/MacOS/anybot-host\n\
                     27000     1 /usr/sbin/sshd\n\
                     27001 27000 /Users/me/anybot\n";
        assert_eq!(app_up(table, 25702).as_deref(), Some("Ghostty"));
        assert_eq!(app_up(table, 26300).as_deref(), Some("AnyBot"));
        assert_eq!(app_up(table, 27001), None);
        assert_eq!(app_up(table, 99), None);
        assert_eq!(app_up("not a table", 1), None);
    }

    #[test]
    fn a_table_whose_parents_go_in_a_circle_is_given_up_on() {
        let table = "10 11 /usr/bin/a\n11 10 /usr/bin/b\n";
        assert_eq!(app_up(table, 10), None);
    }
}
