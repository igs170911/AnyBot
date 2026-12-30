//! A desktop like the one these bugs were seen on (GNOME 50, 2026-12-30): two windows of one Chromium, one of them with
//! its menu open, a text editor over a part of them, and a screen reader that has a window nobody sees.

use proptest::prelude::*;
use zbus::zvariant::OwnedObjectPath;

use super::*;
use desk::desktop;

mod desk;

fn titles(list: &Value) -> Vec<(&str, bool)> {
    let all = list["windows"].as_array().unwrap();
    all.iter()
        .map(|w| (w["title"].as_str().unwrap(), w["active"] == true))
        .collect()
}

fn id_of(list: &Value, title: &str) -> i64 {
    let all = list["windows"].as_array().unwrap();
    let w = all.iter().find(|w| w["title"] == title).unwrap();
    w["window_id"].as_i64().unwrap()
}

const GHOST: &str = "Page - Chromium - Ghost";

// INV-screen-13
#[tokio::test]
async fn the_window_whose_menu_has_the_keys_is_in_front_and_what_nobody_sees_is_no_window() {
    let gnome = Gnome::default();
    // before the menu was opened
    let bare = desktop(&["/chromium/menu", "/shell/d"]).await;
    gnome.list(&bare.asks).await.unwrap();
    let list = gnome.list(&desktop(&[]).await.asks).await.unwrap();
    let mut got = titles(&list);
    got.sort_unstable();
    assert_eq!(
        got,
        [
            ("Notes", false),
            (GHOST, true),
            ("about:blank - Chromium - 貓咪", false)
        ]
    );
}

// INV-screen-13: AnyBot looks for the first time while the menu is open, over one of two windows of one size
#[tokio::test]
async fn a_menu_that_may_be_of_either_window_is_given_to_none() {
    let desk = desktop(&[]).await;
    let gnome = Gnome::default();
    let list = gnome.list(&desk.asks).await.unwrap();
    assert!(titles(&list).iter().all(|(_, active)| !active), "{list}");
}

/// What happens to some windows of one program that are all in one place.
#[derive(Debug, Clone)]
enum Happens {
    Raised(usize),
    Menu,
    MenuGone,
    Closed,
}

proptest! {
    // INV-screen-13
    #[test]
    fn the_window_said_to_be_in_front_is_the_one_that_is(
        n in 2usize..5,
        steps in proptest::collection::vec(
            prop_oneof![
                3 => (0usize..5).prop_map(Happens::Raised),
                2 => Just(Happens::Menu),
                1 => Just(Happens::MenuGone),
                1 => Just(Happens::Closed),
            ],
            1..16,
        ),
    ) {
        let (whole, list) = (Rect { x: 0, y: 0, w: 900, h: 600 }, Rect { x: 500, y: 60, w: 300, h: 400 });
        let top = |key: String, title: String, rect, active| Top {
            obj: (key.clone(), OwnedObjectPath::try_from("/x").unwrap()),
            key, title, rect, active, app: "Chromium".to_owned(), pid: 1,
        };
        // from the lowest up
        let mut order: Vec<usize> = (0..n).collect();
        let (mut menu, mut state) = (false, State::default());
        for step in steps {
            match step {
                Happens::Raised(k) => {
                    menu = false;
                    let k = order.remove(k % order.len());
                    order.push(k);
                }
                Happens::Menu => menu = true,
                Happens::MenuGone => menu = false,
                Happens::Closed if order.len() > 1 => {
                    menu = false;
                    order.pop();
                }
                Happens::Closed => {}
            }
            let front = *order.last().unwrap();
            // the program tells of its windows in the order they were made
            let mut tops: Vec<Top> = (0..n)
                .filter(|k| order.contains(k))
                .map(|k| top(format!("w{k}"), format!("window {k}"), whole, !menu && k == front))
                .collect();
            let shown = |key: String, rect| Actor { key, rect, shown: true, surfaces: Vec::new() };
            let mut actors: Vec<Actor> = order.iter().map(|k| shown(format!("a{k}"), whole)).collect();
            if menu {
                tops.push(top("menu".to_owned(), String::new(), list, true));
                actors.push(shown("m".to_owned(), list));
            }
            let paired = pair::pair(&tops, &actors, &state.before);
            state.remember(&tops, &paired);
            prop_assert_eq!(paired.len(), order.len());
            let said: Vec<&str> = paired.iter().filter(|p| p.active).map(|p| tops[p.top].title.as_str()).collect();
            let want = format!("window {front}");
            prop_assert!(said.is_empty() && menu || said == [want.as_str()], "{:?} is in front, not {:?}", want, said);
            for p in paired.iter().filter(|p| p.known) {
                prop_assert_eq!(tops[p.top].key.replace('w', "a"), p.actor.clone());
            }
        }
    }
}

// INV-screen-13
#[tokio::test]
async fn the_elements_are_of_that_window_alone_and_where_they_are_on_the_screen() {
    let desk = desktop(&["/shell/a", "/chromium/cat"]).await;
    let gnome = Gnome::default();
    let list = gnome.list(&desk.asks).await.unwrap();
    let id = id_of(&list, GHOST);
    let read = gnome.elements(&desk.asks, id, Want::Showing).await.unwrap();
    let all = read["elements"].as_array().unwrap();
    let place = |name: &str| {
        let e = all
            .iter()
            .find(|e| e["label"] == name && e["role"] != "document web")?;
        Some((e["frame"]["x"].as_i64()?, e["frame"]["y"].as_i64()?))
    };
    // 66,32 is where the dock and the top bar leave the window
    assert_eq!(place("Reply"), Some((166, 225)));
    assert_eq!(place("New tab"), Some((784, 124)));
    assert_eq!(place("Under the menu"), None, "it cannot be pressed there");
    assert_eq!(place("Of a closed list"), None);
    assert_eq!(place("Far below"), None, "it is scrolled away");
    let found = gnome
        .elements(&desk.asks, id, Want::Named("far"))
        .await
        .unwrap();
    let found = found["elements"].as_array().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["description"], "off-screen");
}

// INV-screen-13
#[tokio::test]
async fn a_window_keeps_its_number_when_another_is_closed() {
    let gnome = Gnome::default();
    let before = gnome.list(&desktop(&[]).await.asks).await.unwrap();
    let closed = desktop(&["/chromium/cat", "/shell/a"]).await;
    let after = gnome.list(&closed.asks).await.unwrap();
    assert_eq!(after["windows"].as_array().unwrap().len(), 2);
    for title in ["Notes", GHOST] {
        assert_eq!(id_of(&before, title), id_of(&after, title));
    }
    assert!(
        gnome
            .elements(&closed.asks, 99, Want::Showing)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn another_desktop_is_left_to_the_driver() {
    let kde = desktop(&["/shell"]).await;
    assert!(Gnome::default().list(&kde.asks).await.is_none());
}
