//! What the fields of a window hold (#698): the driver lists a field without its text on Linux, so the text is read
//! from the desktop's accessibility tree ([`crate::atspi`]) and put on the element it belongs to: the same role and
//! name, the one of the same size first, else the same place in the tree's order. A password is never read.

use crate::backend::Element;

/// A field the accessibility tree has, in the tree's order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Field {
    pub role: String,
    pub name: String,
    pub size: (i32, i32),
    pub value: String,
}

/// The roles whose text is read: a person sees what they hold.
pub(crate) const FIELD_ROLES: &[&str] = &[
    "entry",
    "text",
    "spin button",
    "combo box",
    "slider",
    "terminal",
    "editbar",
];

/// Whether a field of `role` is read; a password field never is.
pub(crate) fn readable(role: &str) -> bool {
    let role = role.to_lowercase();
    !role.contains("password") && FIELD_ROLES.contains(&role.as_str())
}

/// A long value keeps its start and its end (a terminal's prompt and newest output are at the end).
const HEAD: usize = 160;
const TAIL: usize = 400;

/// `v` on one line, at most about [`HEAD`] + [`TAIL`] characters.
pub(crate) fn shorten(v: &str) -> String {
    let flat: String = v
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let n = flat.chars().count();
    if n <= HEAD + TAIL + 20 {
        return flat;
    }
    let head: String = flat.chars().take(HEAD).collect();
    let tail: String = flat.chars().skip(n - TAIL).collect();
    format!("{head} … {tail}")
}

fn close(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2
}

/// Put each field's value on its element, where the element has none: of the fields with the element's role and name,
/// the first unused one of its size, else the one at the same place among them as the element among its own.
pub(crate) fn fill(elements: &mut [Element], fields: &[Field]) {
    let mut used = vec![false; fields.len()];
    let mut nth: std::collections::HashMap<(String, String), usize> =
        std::collections::HashMap::new();
    for e in elements.iter_mut() {
        if !readable(&e.role) {
            continue;
        }
        let k = nth.entry((e.role.clone(), e.name.clone())).or_insert(0);
        let same: Vec<usize> = (0..fields.len())
            .filter(|&i| fields[i].role == e.role && fields[i].name == e.name)
            .collect();
        let size = (e.rect.w, e.rect.h);
        let pick = same
            .iter()
            .copied()
            .find(|&i| !used[i] && close(fields[i].size, size))
            .or_else(|| same.get(*k).copied().filter(|&i| !used[i]));
        *k += 1;
        if let Some(i) = pick {
            used[i] = true;
            if e.value.is_empty() && !fields[i].value.trim().is_empty() {
                e.value = shorten(&fields[i].value);
            }
        }
    }
}

#[cfg(test)]
mod tests;
