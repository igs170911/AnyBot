//! Finding an installed program by what the Bot calls it (#699): `open_app` with a guessed name ("gnome-calculator",
//! "Calculator", "計算機") opens the program this computer has for it, matched without case or accents against its
//! name, the name it is started by, its generic name, keywords and categories (a Linux `.desktop` file, a Mac's
//! `.app`). Two or more that fit as well are named back, so the Bot picks one instead of guessing again.

use std::path::{Path, PathBuf};

use crate::words;

/// One program this computer has.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Installed {
    /// The name people see (`Omacalc`, `Files`).
    pub name: String,
    /// What starts it (the `Exec` line without its `%f` codes, or a Mac app's name).
    pub launch: String,
    /// The file's own name (`org.gnome.Nautilus`), its generic and localized names, keywords and categories.
    pub words: Vec<String>,
}

/// Words that name who made a program, not what it is (`gnome-calculator` is a calculator).
const MAKERS: &[&str] = &[
    "gnome", "kde", "org", "com", "xfce", "mate", "lxqt", "app", "desktop",
];

/// Most programs named back when several fit, or listed when none does.
const MOST_NAMED: usize = 8;
const MOST_LISTED: usize = 60;

/// `s` without case, accents or anything but letters and digits: `Écran-Calc` and `ecrancalc` are the same.
pub(crate) fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// A Latin letter without its accent.
fn plain(c: char) -> char {
    const FROM: &str = "àáâãäåāăąçćčďèéêëēĕėęěìíîïīĭįıñńňòóôõöøōŏőùúûüūŭůűųýÿśšşźżžłđ";
    const TO: &str = "aaaaaaaaacccdeeeeeeeeeiiiiiiiinnnoooooooooouuuuuuuuuyysssszzzld";
    FROM.chars()
        .position(|f| f == c)
        .and_then(|i| TO.chars().nth(i))
        .unwrap_or(c)
}

/// What the Bot asked for, as the plain word to look for: without the makers' words, and a generic word in another
/// language as the category it means (`計算機` is `calculator`).
fn core_of(asked: &str) -> String {
    if let Some((_, means)) = words::GENERIC_APPS.iter().find(|(w, _)| asked.contains(w)) {
        return (*means).to_owned();
    }
    let parts: Vec<String> = asked
        .split(|c: char| !c.is_alphanumeric())
        .map(fold)
        .filter(|p| !p.is_empty() && !MAKERS.contains(&p.as_str()))
        .collect();
    parts.concat()
}

/// The program `launch` starts, without its path and arguments.
fn program_of(launch: &str) -> String {
    let first = launch.split_whitespace().next().unwrap_or("");
    fold(first.rsplit('/').next().unwrap_or(first))
}

/// How well `app` fits what was `asked` (`core` its plain word): 0 not at all, 4 by its own name.
fn score(app: &Installed, asked: &str, core: &str) -> u8 {
    let (name, prog) = (fold(&app.name), program_of(&app.launch));
    let words: Vec<String> = app.words.iter().map(|w| fold(w)).collect();
    let is = |w: &str| !w.is_empty() && (w == asked || w == core);
    if is(&name) || is(&prog) {
        return 4;
    }
    if words.iter().any(|w| is(w)) {
        return 3;
    }
    let near = |w: &str| core.chars().count() >= 4 && w.contains(core);
    if near(&name) || near(&prog) || words.iter().any(|w| near(w)) {
        return 2;
    }
    0
}

/// What the search found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Found {
    One(Installed),
    /// Several fit as well: their names, to choose from.
    Many(Vec<String>),
    /// Nothing fits: the names of what is installed.
    Nothing(Vec<String>),
}

/// The program of `apps` that `asked` names.
pub(crate) fn find(asked: &str, apps: &[Installed]) -> Found {
    let (whole, core) = (fold(asked), core_of(asked));
    let scored: Vec<(u8, &Installed)> = apps.iter().map(|a| (score(a, &whole, &core), a)).collect();
    let top = scored.iter().map(|(s, _)| *s).max().unwrap_or(0);
    let mut best: Vec<&Installed> = scored
        .iter()
        .filter(|(s, _)| top > 0 && *s == top)
        .map(|(_, a)| *a)
        .collect();
    best.dedup_by(|a, b| a.launch == b.launch);
    match best.as_slice() {
        [one] => Found::One((*one).clone()),
        [] => {
            let mut names: Vec<String> = apps.iter().map(|a| a.name.clone()).collect();
            names.sort();
            names.dedup();
            names.truncate(MOST_LISTED);
            Found::Nothing(names)
        }
        many => Found::Many(
            many.iter()
                .take(MOST_NAMED)
                .map(|a| a.name.clone())
                .collect(),
        ),
    }
}

/// The program a `.desktop` file (`id` its file name without `.desktop`) describes, unless it is hidden or not one.
pub(crate) fn from_desktop(id: &str, text: &str) -> Option<Installed> {
    let mut app = Installed {
        words: vec![id.to_owned()],
        ..Installed::default()
    };
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let base = key.split('[').next().unwrap_or(key);
        match base {
            "Type" if value != "Application" => return None,
            "NoDisplay" | "Hidden" if value == "true" => return None,
            "Name" if key == "Name" => value.clone_into(&mut app.name),
            "Exec" => app.launch = exec_line(value),
            "Name" | "GenericName" | "Keywords" | "Categories" => app.words.extend(
                value
                    .split(';')
                    .map(str::trim)
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned),
            ),
            _ => {}
        }
    }
    (!app.name.is_empty() && !app.launch.is_empty()).then_some(app)
}

/// An `Exec` line without its field codes (`%f`, `%U`…).
fn exec_line(value: &str) -> String {
    value
        .split_whitespace()
        .filter(|p| !(p.len() == 2 && p.starts_with('%')))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where this computer keeps its programs' descriptions.
fn places() -> Vec<PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    if cfg!(target_os = "macos") {
        return vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            home.join("Applications"),
        ];
    }
    vec![
        home.join(".local/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
    ]
}

/// The programs described in `dir`: `.desktop` files, or a Mac's `.app` folders.
fn in_place(dir: &Path) -> Vec<Installed> {
    let Ok(list) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in list.flatten() {
        let path = entry.path();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match path.extension().and_then(|e| e.to_str()) {
            Some("desktop") => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                out.extend(from_desktop(&stem, &text));
            }
            Some("app") => out.push(Installed {
                name: stem.clone(),
                launch: stem,
                words: Vec::new(),
            }),
            _ => {}
        }
    }
    out
}

/// The programs installed on this computer; the first place that has one wins (the person's own over the system's).
pub(crate) fn installed() -> Vec<Installed> {
    let mut out: Vec<Installed> = Vec::new();
    for dir in places() {
        for app in in_place(&dir) {
            if !out
                .iter()
                .any(|a| a.name == app.name && a.launch == app.launch)
            {
                out.push(app);
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
