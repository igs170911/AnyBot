//! Finding a program by a guessed name (#699).

use proptest::prelude::*;

use super::*;

const OMACALC: &str = "[Desktop Entry]\nType=Application\nName=Omacalc\nGenericName=Calculator\n\
Exec=omacalc %U\nCategories=Utility;Calculator;\nKeywords=calculator;calc;math;\n\n[Desktop Action x]\nName=Other\n";

fn app(name: &str, launch: &str, words: &[&str]) -> Installed {
    Installed {
        name: name.into(),
        launch: launch.into(),
        words: words.iter().map(|w| (*w).to_owned()).collect(),
    }
}

fn here() -> Vec<Installed> {
    vec![
        from_desktop("omacalc", OMACALC).unwrap(),
        app(
            "Files",
            "nautilus --new-window",
            &["org.gnome.Nautilus", "Utility", "Core", "FileManager"],
        ),
        app(
            "LibreOffice Calc",
            "libreoffice --calc",
            &["libreoffice-calc", "Office", "Spreadsheet"],
        ),
        app(
            "LibreOffice Writer",
            "libreoffice --writer",
            &["libreoffice-writer", "Office", "WordProcessor"],
        ),
        app("Alacritty", "alacritty", &["Alacritty", "TerminalEmulator"]),
        app("foot", "foot", &["foot", "TerminalEmulator"]),
    ]
}

fn launched(asked: &str) -> Option<String> {
    match find(asked, &here()) {
        Found::One(a) => Some(a.launch),
        _ => None,
    }
}

#[test]
fn a_desktop_file_gives_its_name_launch_and_words_and_a_hidden_one_nothing() {
    let a = from_desktop("omacalc", OMACALC).unwrap();
    assert_eq!(a.name, "Omacalc");
    assert_eq!(a.launch, "omacalc");
    assert!(a.words.iter().any(|w| w == "Calculator"));
    // an action's own name is not the program's
    assert!(!a.words.iter().any(|w| w == "Other"));
    assert!(from_desktop("x", "[Desktop Entry]\nType=Link\nName=x\nExec=x\n").is_none());
    assert!(from_desktop("x", "[Desktop Entry]\nName=x\nExec=x\nNoDisplay=true\n").is_none());
    assert!(from_desktop("x", "[Desktop Entry]\nName=x\n").is_none());
}

#[test]
fn a_guessed_or_generic_name_opens_the_program_this_computer_has() {
    for asked in [
        "gnome-calculator",
        "Calculator",
        "calculator",
        "計算機",
        "计算器",
        "omacalc",
        "OMACALC",
    ] {
        assert_eq!(launched(asked).as_deref(), Some("omacalc"), "{asked}");
    }
    for asked in ["nautilus", "Files", "org.gnome.Nautilus", "檔案管理員"] {
        assert_eq!(
            launched(asked).as_deref(),
            Some("nautilus --new-window"),
            "{asked}"
        );
    }
}

#[test]
fn two_that_fit_as_well_are_named_back_and_none_lists_what_is_here() {
    match find("terminal", &here()) {
        Found::Many(names) => {
            assert!(names.contains(&"Alacritty".to_owned()) && names.contains(&"foot".to_owned()));
        }
        other => unreachable!("{other:?}"),
    }
    match find("photoshop", &here()) {
        Found::Nothing(names) => assert!(names.contains(&"Omacalc".to_owned())),
        other => unreachable!("{other:?}"),
    }
}

/// A word with some of its letters in capitals and some Latin vowels with an accent.
fn spelled(word: &'static str) -> impl Strategy<Value = String> {
    proptest::collection::vec((any::<bool>(), any::<bool>()), word.len()).prop_map(move |how| {
        word.chars()
            .zip(how)
            .map(|(c, (upper, accent))| {
                let c = match (accent, c) {
                    (true, 'a') => 'á',
                    (true, 'e') => 'é',
                    (true, 'o') => 'ö',
                    (true, 'u') => 'ü',
                    _ => c,
                };
                if upper {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    c
                }
            })
            .collect()
    })
}

proptest! {
    // #699: case and accents never change which program a name finds
    #[test]
    fn case_and_accents_do_not_matter(
        name in spelled("calculator"),
        maker in prop_oneof![Just(""), Just("gnome-"), Just("org.kde."), Just("Gnome ")],
    ) {
        let asked = format!("{maker}{name}");
        let got = launched(&asked);
        prop_assert_eq!(got.as_deref(), Some("omacalc"), "{}", asked);
    }

    // a program is always found by its own name, whatever else is installed beside it
    #[test]
    fn a_program_is_found_by_its_own_name(name in "[A-Za-z][A-Za-z0-9]{3,12}", others in 0usize..4) {
        let mut apps = here().into_iter().take(others).collect::<Vec<_>>();
        apps.push(app(&name, &name.to_lowercase(), &[]));
        let found = find(&name, &apps);
        prop_assert!(matches!(&found, Found::One(a) if a.name == name), "{:?}", found);
    }
}

#[test]
fn a_folder_of_desktop_files_and_mac_apps_lists_each_program_once() {
    let d = anybot_store::scratch::path("screen-tests", "apps-in-place");
    let _ = std::fs::remove_dir_all(&d);
    assert!(std::fs::create_dir_all(d.join("Calculator.app")).is_ok());
    let desktop = "[Desktop Entry]\nType=Application\nName=Files\nExec=nautilus %U\n";
    assert!(std::fs::write(d.join("org.gnome.Nautilus.desktop"), desktop).is_ok());
    assert!(std::fs::write(d.join("notes.txt"), "not a program").is_ok());
    let mut names: Vec<String> = in_place(&d).into_iter().map(|p| p.name).collect();
    names.sort();
    assert_eq!(names, ["Calculator", "Files"]);
    assert!(in_place(&d.join("missing")).is_empty());
}
