//! The Linux desktop's accessibility tree read directly over D-Bus (#698), for what cua-driver does not give: the
//! switch that makes programs publish their trees at all (`org.a11y.Status.IsEnabled`, what a screen reader turns on),
//! and the text a window's fields hold (the driver lists a field without it on Linux).

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use serde::de::DeserializeOwned;
use tokio::task::JoinSet;
use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Type};

use crate::backend::Rect;
use crate::values::{Field, readable};

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
/// The most nodes of one window looked at, the most asked at once, and the longest the whole read may take: a page's
/// tree can be thousands of nodes, and every look reads it.
const MAX_NODES: usize = 4000;
const AT_ONCE: usize = 48;
const BUDGET: Duration = Duration::from_millis(1500);
/// The most characters of a field read (a terminal or a document can hold a whole book).
const MAX_CHARS: i32 = 4000;

pub(crate) type Obj = (String, OwnedObjectPath);

/// The states of a node that are asked for, by their number in the accessibility tree.
pub(crate) const ACTIVE: u32 = 1;
pub(crate) const CHECKED: u32 = 4;
pub(crate) const ENABLED: u32 = 8;
pub(crate) const EXPANDED: u32 = 10;
pub(crate) const FOCUSED: u32 = 12;
pub(crate) const SELECTED: u32 = 23;
pub(crate) const SENSITIVE: u32 = 24;
pub(crate) const SHOWING: u32 = 25;
pub(crate) const VISIBLE: u32 = 30;

/// What a place is counted from: the screen (on Wayland the program's window), or the window.
pub(crate) const SCREEN: u32 = 0;
const WINDOW: u32 = 1;

/// The states a node has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct States(u64);

impl States {
    pub(crate) fn has(self, state: u32) -> bool {
        self.0 & (1 << state) != 0
    }

    /// The two halves the tree answers with, the low one first.
    fn of(halves: &[u32]) -> Self {
        let half = |i: usize| halves.get(i).copied().map_or(0, u64::from);
        Self(half(0) | (half(1) << 32))
    }
}

/// `ask` done for all of `list` at the same time; the answers in the order of the list, without the ones that broke.
pub(crate) async fn each<T, R, F, A>(c: &Connection, list: Vec<T>, ask: A) -> Vec<R>
where
    T: Send + 'static,
    R: Send + 'static,
    F: Future<Output = R> + Send + 'static,
    A: Fn(Connection, T) -> F,
{
    let mut running = JoinSet::new();
    for (i, one) in list.into_iter().enumerate() {
        let asked = ask(c.clone(), one);
        running.spawn(async move { (i, asked.await) });
    }
    let mut out = Vec::new();
    while let Some(done) = running.join_next().await {
        out.extend(done.ok());
    }
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

async fn call<B, R>(c: &Connection, o: &Obj, iface: &str, method: &str, body: &B) -> Option<R>
where
    B: serde::Serialize + Type,
    R: DeserializeOwned + Type,
{
    let reply = c
        .call_method(Some(o.0.as_str()), o.1.as_str(), Some(iface), method, body)
        .await
        .ok()?;
    reply.body().deserialize::<R>().ok()
}

async fn property(c: &Connection, o: &Obj, iface: &str, name: &str) -> Option<OwnedValue> {
    call(
        c,
        o,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(iface, name),
    )
    .await
}

/// Make programs publish their accessibility trees when the desktop has that off; programs started from now on do.
/// True when it was off and is on now. The screen reader setting is left alone: on GNOME it starts one, which speaks.
pub(crate) async fn switch_on(session: Option<&str>) -> bool {
    let Some(c) = connect(session).await else {
        return false;
    };
    let bus = || zbus::Proxy::new(&c, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status");
    let Ok(p) = bus().await else { return false };
    if p.get_property::<bool>("IsEnabled").await.unwrap_or(true) {
        return false;
    }
    p.set_property("IsEnabled", true).await.is_ok()
}

async fn connect(address: Option<&str>) -> Option<Connection> {
    match address {
        Some(a) => zbus::connection::Builder::address(a)
            .ok()?
            .build()
            .await
            .ok(),
        None => Connection::session().await.ok(),
    }
}

/// The accessibility bus: the one given (`AT_SPI_BUS_ADDRESS`), else the one the session bus names.
pub(crate) async fn bus(given: Option<&str>, session: Option<&str>) -> Option<Connection> {
    if given.is_some() {
        return connect(given).await;
    }
    bus_on(&connect(session).await?).await
}

/// The accessibility bus the session bus `s` names.
pub(crate) async fn bus_on(s: &Connection) -> Option<Connection> {
    let reply = s
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .await
        .ok()?;
    let address: String = reply.body().deserialize().ok()?;
    connect(Some(&address)).await
}

fn obj(bus: &str, path: &str) -> Option<Obj> {
    Some((
        bus.to_owned(),
        OwnedObjectPath::try_from(path.to_owned()).ok()?,
    ))
}

/// What lists the programs that publish a tree.
pub(crate) fn registry() -> Option<Obj> {
    obj("org.a11y.atspi.Registry", ROOT)
}

pub(crate) async fn children(c: &Connection, o: &Obj) -> Option<Vec<Obj>> {
    call(c, o, ACCESSIBLE, "GetChildren", &()).await
}

pub(crate) async fn name(c: &Connection, o: &Obj) -> Option<String> {
    let name = property(c, o, ACCESSIBLE, "Name").await?;
    String::try_from(name).ok()
}

pub(crate) async fn role(c: &Connection, o: &Obj) -> Option<u32> {
    call(c, o, ACCESSIBLE, "GetRole", &()).await
}

/// The name of a node's role; empty when it does not say.
pub(crate) async fn role_name(c: &Connection, o: &Obj) -> String {
    call(c, o, ACCESSIBLE, "GetRoleName", &())
        .await
        .unwrap_or_default()
}

/// A node's name and what is said about it, asked in one go.
pub(crate) async fn words(c: &Connection, o: &Obj) -> (String, String) {
    let all: Option<HashMap<String, OwnedValue>> = call(
        c,
        o,
        "org.freedesktop.DBus.Properties",
        "GetAll",
        &(ACCESSIBLE,),
    )
    .await;
    let mut all = all.unwrap_or_default();
    let mut take = |k: &str| {
        let v = all.remove(k).and_then(|v| String::try_from(v).ok());
        v.unwrap_or_default()
    };
    (take("Name"), take("Description"))
}

pub(crate) async fn states(c: &Connection, o: &Obj) -> States {
    let halves: Option<Vec<u32>> = call(c, o, ACCESSIBLE, "GetState", &()).await;
    States::of(&halves.unwrap_or_default())
}

/// Where a node is, counted from `from` ([`SCREEN`]).
pub(crate) async fn place(c: &Connection, o: &Obj, from: u32) -> Option<Rect> {
    let got: Option<(i32, i32, i32, i32)> =
        call(c, o, "org.a11y.atspi.Component", "GetExtents", &(from,)).await;
    got.map(|(x, y, w, h)| Rect { x, y, w, h })
}

/// What to count the places of the program of `o` from: GTK 4 answers only when asked for the place in the window.
pub(crate) async fn coords_of(c: &Connection, o: &Obj) -> u32 {
    let Some(root) = obj(&o.0, ROOT) else {
        return SCREEN;
    };
    let ask = async |name: &str| {
        let v = property(c, &root, "org.a11y.atspi.Application", name).await?;
        String::try_from(v).ok()
    };
    let (kit, version) = (ask("ToolkitName").await, ask("Version").await);
    let four = version.is_some_and(|v| v.starts_with("4."));
    if four && kit.is_some_and(|k| k.eq_ignore_ascii_case("gtk")) {
        WINDOW
    } else {
        SCREEN
    }
}

/// The process of the program `o` is of.
pub(crate) async fn pid(c: &Connection, o: &Obj) -> Option<u32> {
    let dbus = obj("org.freedesktop.DBus", "/org/freedesktop/DBus")?;
    call(
        c,
        &dbus,
        "org.freedesktop.DBus",
        "GetConnectionUnixProcessID",
        &(o.0.as_str(),),
    )
    .await
}

/// Whether `o` is over a point of the screen; one that is hidden is nowhere.
pub(crate) async fn holds(c: &Connection, o: &Obj, (x, y): (i32, i32)) -> bool {
    place(c, o, SCREEN).await.is_some_and(|r| {
        let within = |at: i32, from: i32, size: i32| {
            (i64::from(from)..i64::from(from) + i64::from(size)).contains(&i64::from(at))
        };
        within(x, r.x, r.w) && within(y, r.y, r.h)
    })
}

/// The top window of the program `pid` whose name is `title` (or holds it, or is held by it).
async fn window_of(c: &Connection, pid: u32, title: &str) -> Option<Obj> {
    for app in children(c, &registry()?).await? {
        if self::pid(c, &app).await != Some(pid) {
            continue;
        }
        let mut named = Vec::new();
        for t in children(c, &obj(&app.0, ROOT)?).await? {
            named.push((self::name(c, &t).await.unwrap_or_default(), t));
        }
        let names: Vec<&str> = named.iter().map(|(n, _)| n.as_str()).collect();
        let pick = pick_top(&names, title)?;
        return Some(named.swap_remove(pick).1);
    }
    None
}

/// Which of a program's top windows is the one named `title`: the same name, else one holding the other, else the
/// only one there is.
fn pick_top(names: &[&str], title: &str) -> Option<usize> {
    names
        .iter()
        .position(|n| *n == title)
        .or_else(|| {
            names.iter().position(|n| {
                !n.is_empty() && !title.is_empty() && (title.contains(n) || n.contains(title))
            })
        })
        .or_else(|| (names.len() == 1).then_some(0))
}

/// What a field shows: its text, else its number (a slider, a spin button).
pub(crate) async fn text_of(c: &Connection, o: &Obj) -> String {
    let count = property(c, o, "org.a11y.atspi.Text", "CharacterCount")
        .await
        .and_then(|v| i32::try_from(v).ok());
    if let Some(n) = count {
        let text: Option<String> = call(
            c,
            o,
            "org.a11y.atspi.Text",
            "GetText",
            &(0i32, n.min(MAX_CHARS)),
        )
        .await;
        return text.unwrap_or_default();
    }
    property(c, o, "org.a11y.atspi.Value", "CurrentValue")
        .await
        .and_then(|v| f64::try_from(v).ok())
        .map(|f| f.to_string())
        .unwrap_or_default()
}

/// One node: its role, its children, and what it holds when it is a field.
async fn visit(c: Connection, o: Obj) -> (String, Vec<Obj>, Option<Field>) {
    let role: String = call(&c, &o, ACCESSIBLE, "GetRoleName", &())
        .await
        .unwrap_or_default();
    if !readable(&role) {
        let kids: Vec<Obj> = call(&c, &o, ACCESSIBLE, "GetChildren", &())
            .await
            .unwrap_or_default();
        return (role, kids, None);
    }
    let name = property(&c, &o, ACCESSIBLE, "Name")
        .await
        .and_then(|v| String::try_from(v).ok())
        .unwrap_or_default();
    let (_, _, w, h): (i32, i32, i32, i32) =
        call(&c, &o, "org.a11y.atspi.Component", "GetExtents", &(1u32,))
            .await
            .unwrap_or_default();
    let value = text_of(&c, &o).await;
    let field = Field {
        role: role.clone(),
        name,
        size: (w, h),
        value,
    };
    // a field's children (an entry's text, a combo box's list) hold nothing more to read
    (role, Vec::new(), Some(field))
}

/// The fields of the window `title` of the program `pid`, in the tree's order; nothing when it cannot be read in time.
pub(crate) async fn fields(c: &Connection, pid: u32, title: &str) -> Vec<Field> {
    tokio::time::timeout(BUDGET, walk(c, pid, title))
        .await
        .unwrap_or_default()
}

async fn walk(c: &Connection, pid: u32, title: &str) -> Vec<Field> {
    let Some(top) = window_of(c, pid, title).await else {
        return Vec::new();
    };
    let mut queue: VecDeque<(Vec<u32>, Obj)> = VecDeque::from([(Vec::new(), top)]);
    let mut running = JoinSet::new();
    let mut found: Vec<(Vec<u32>, Field)> = Vec::new();
    let mut seen = 0;
    loop {
        while running.len() < AT_ONCE && seen < MAX_NODES {
            let Some((path, o)) = queue.pop_front() else {
                break;
            };
            seen += 1;
            let c = c.clone();
            running.spawn(async move { (path, visit(c, o).await) });
        }
        let (path, (_, kids, field)) = match running.join_next().await {
            None => break,
            Some(Err(_)) => continue,
            Some(Ok(done)) => done,
        };
        if let Some(f) = field {
            found.push((path.clone(), f));
        }
        for (i, k) in kids.into_iter().enumerate() {
            let mut p = path.clone();
            p.push(u32::try_from(i).unwrap_or(u32::MAX));
            queue.push_back((p, k));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(_, f)| f).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_found_by_its_name_then_by_part_of_it_then_as_the_only_one() {
        let names = ["Omnibox", "probe page - Chromium", ""];
        assert_eq!(pick_top(&names, "probe page - Chromium"), Some(1));
        assert_eq!(
            pick_top(&names, "probe page - Chromium [chromium]"),
            Some(1)
        );
        assert_eq!(pick_top(&names, "something else"), None);
        assert_eq!(pick_top(&["whatever"], "something else"), Some(0));
        assert_eq!(pick_top(&[], "x"), None);
    }

    #[test]
    fn the_states_are_read_from_both_halves() {
        let s = States::of(&[1 << ACTIVE | 1 << VISIBLE, 1]);
        assert!(s.has(ACTIVE) && s.has(VISIBLE) && s.has(32));
        assert!(!s.has(SHOWING) && !States::of(&[]).has(ACTIVE));
    }

    #[test]
    fn an_object_needs_a_valid_path() {
        assert!(obj(":1.2", ROOT).is_some());
        assert!(obj(":1.2", "not a path").is_none());
    }
}
