//! The accessibility tree of such a desktop, served on a bus of the test's own.

use zbus::zvariant::OwnedObjectPath;

use crate::portal::peer;

const FRAME: u32 = 23;
const OTHER: u32 = 39;
/// Shows and is drawn.
const SEEN: u32 = 1 << 25 | 1 << 30 | 1 << 8 | 1 << 24;
const FRONT: u32 = SEEN | 1 << 1;
/// Scrolled out of the page's sight.
const AWAY: u32 = 1 << 30 | 1 << 8 | 1 << 24;

type Place = (i32, i32, i32, i32);
type Row = (
    &'static str,
    &'static str,
    u32,
    &'static str,
    Place,
    u32,
    &'static [&'static str],
);

struct Thing(Row);

fn bus_of(path: &str) -> String {
    let n = ["/chromium", "/editor", "/orca", "/shell"]
        .iter()
        .position(|p| path.starts_with(p));
    format!(":1.{}", n.unwrap_or(9))
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Thing {
    #[zbus(property)]
    fn name(&self) -> String {
        self.0.1.to_owned()
    }
    #[zbus(property)]
    fn description(&self) -> String {
        String::new()
    }
    fn get_role(&self) -> u32 {
        self.0.2
    }
    fn get_role_name(&self) -> String {
        self.0.3.to_owned()
    }
    fn get_state(&self) -> Vec<u32> {
        vec![self.0.5, 0]
    }
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        let to = |p: &&str| (bus_of(p), OwnedObjectPath::try_from(*p).unwrap());
        self.0.6.iter().map(to).collect()
    }
}

struct Where(Place);

#[zbus::interface(name = "org.a11y.atspi.Component")]
impl Where {
    fn get_extents(&self, _kind: u32) -> (Place,) {
        (self.0,)
    }
}

/// The bus itself, which knows the process behind a name.
struct Names;

#[zbus::interface(name = "org.freedesktop.DBus")]
impl Names {
    #[zbus(name = "GetConnectionUnixProcessID")]
    fn pid(&self, name: &str) -> u32 {
        100 + name.trim_start_matches(":1.").parse::<u32>().unwrap()
    }
}

const FULL: Place = (0, 0, 1214, 768);
const SHOWN: Place = (66, 32, 1214, 768);
const NONE: Place = (0, 0, 0, 0);

const ROWS: &[Row] = &[
    (
        "/org/a11y/atspi/accessible/root",
        "main",
        OTHER,
        "",
        NONE,
        0,
        &["/orca", "/chromium", "/editor", "/shell"],
    ),
    ("/orca", "orca", OTHER, "application", NONE, 0, &["/orca/w"]),
    (
        "/orca/w",
        "Screen Reader",
        FRAME,
        "frame",
        (0, 0, 400, 300),
        SEEN,
        &[],
    ),
    (
        "/chromium",
        "Chromium",
        OTHER,
        "application",
        NONE,
        0,
        &[
            "/chromium/cat",
            "/chromium/ghost",
            "/chromium/menu",
            "/chromium/old",
        ],
    ),
    (
        "/chromium/cat",
        "about:blank - Chromium - 貓咪",
        FRAME,
        "frame",
        FULL,
        SEEN,
        &["/chromium/cat/b"],
    ),
    (
        "/chromium/cat/b",
        "Of the other window",
        43,
        "button",
        (10, 10, 50, 20),
        SEEN,
        &[],
    ),
    (
        "/chromium/ghost",
        "Page - Chromium - Ghost",
        FRAME,
        "frame",
        FULL,
        SEEN,
        &["/chromium/ghost/page", "/chromium/ghost/bar"],
    ),
    (
        "/chromium/ghost/bar",
        "Ghost",
        43,
        "button",
        (1138, 46, 34, 34),
        SEEN,
        &[],
    ),
    (
        "/chromium/ghost/page",
        "Page",
        95,
        "document web",
        (0, 143, 1214, 625),
        SEEN,
        &[
            "/chromium/ghost/reply",
            "/chromium/ghost/far",
            "/chromium/ghost/under",
        ],
    ),
    (
        "/chromium/ghost/reply",
        "Reply",
        43,
        "button",
        (100, 193, 200, 40),
        SEEN,
        &[],
    ),
    (
        "/chromium/ghost/far",
        "Far below",
        43,
        "button",
        (0, 3143, 75, 21),
        AWAY,
        &[],
    ),
    (
        "/chromium/ghost/under",
        "Under the menu",
        43,
        "button",
        (720, 300, 40, 20),
        SEEN,
        &[],
    ),
    // the menu that is open, and one that was closed but is still told of
    (
        "/chromium/menu",
        "",
        FRAME,
        "frame",
        (694, 68, 500, 600),
        FRONT,
        &["/chromium/menu/new"],
    ),
    (
        "/chromium/menu/new",
        "New tab",
        35,
        "menu item",
        (718, 92, 152, 58),
        SEEN,
        &[],
    ),
    (
        "/chromium/old",
        "",
        FRAME,
        "frame",
        (99, 25, 1051, 218),
        SEEN,
        &["/chromium/old/x"],
    ),
    (
        "/chromium/old/x",
        "Of a closed list",
        35,
        "menu item",
        (110, 30, 100, 20),
        SEEN,
        &[],
    ),
    (
        "/editor",
        "gnome-text-editor",
        OTHER,
        "application",
        NONE,
        0,
        &["/editor/w"],
    ),
    (
        "/editor/w",
        "Notes",
        FRAME,
        "frame",
        (0, 0, 700, 520),
        SEEN,
        &[],
    ),
    (
        "/shell",
        "gnome-shell",
        OTHER,
        "application",
        NONE,
        0,
        &["/shell/stage"],
    ),
    (
        "/shell/stage",
        "Main stage",
        69,
        "window",
        (0, 54, 87, 55),
        SEEN,
        &["/shell/ui"],
    ),
    (
        "/shell/ui",
        "",
        OTHER,
        "panel",
        (0, 0, 1280, 800),
        SEEN,
        &["/shell/overview", "/shell/windows"],
    ),
    (
        "/shell/overview",
        "Overview",
        OTHER,
        "panel",
        (0, 0, 1280, 800),
        0,
        &[],
    ),
    (
        "/shell/windows",
        "Window group",
        OTHER,
        "panel",
        NONE,
        SEEN,
        &[
            "/shell/desk",
            "/shell/a",
            "/shell/b",
            "/shell/c",
            "/shell/d",
        ],
    ),
    (
        "/shell/desk",
        "",
        OTHER,
        "panel",
        (0, 0, 1280, 800),
        SEEN,
        &[],
    ),
    (
        "/shell/a",
        "Wayland window",
        OTHER,
        "panel",
        SHOWN,
        SEEN,
        &[],
    ),
    (
        "/shell/b",
        "Wayland window",
        OTHER,
        "panel",
        (298, 131, 750, 570),
        SEEN,
        &[],
    ),
    (
        "/shell/c",
        "Wayland window",
        OTHER,
        "panel",
        SHOWN,
        SEEN,
        &["/shell/c/box"],
    ),
    (
        "/shell/c/box",
        "",
        OTHER,
        "panel",
        SHOWN,
        SEEN,
        &["/shell/c/one"],
    ),
    ("/shell/c/one", "", OTHER, "panel", SHOWN, SEEN, &[]),
    (
        "/shell/d",
        "Wayland window",
        OTHER,
        "panel",
        (760, 100, 500, 600),
        SEEN,
        &[],
    ),
];

/// The desktop without what is under one of `gone`.
pub(super) async fn desktop(gone: &[&str]) -> peer::Pair {
    let pair = peer::pair().await;
    let server = pair.served.object_server();
    for row in ROWS {
        if gone.iter().any(|g| row.0.starts_with(g)) {
            continue;
        }
        let mut row = *row;
        // the window under a menu is not the active one while the menu is open
        if row.0 == "/chromium/ghost" && gone.contains(&"/chromium/menu") {
            row.5 = FRONT;
        }
        server.at(row.0, Thing(row)).await.unwrap();
        server.at(row.0, Where(row.4)).await.unwrap();
    }
    server.at("/org/freedesktop/DBus", Names).await.unwrap();
    pair
}
