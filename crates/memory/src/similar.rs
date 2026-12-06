//! Each note's most alike notes (FR-mem-32, 36): worked out from the average vector of its chunks, and again only for a changed note and the notes it may enter or leave the list of.

use std::collections::{HashMap, HashSet};

/// Most alike notes kept per note.
pub const PER_NOTE: usize = 5;

/// Note → its most alike notes, best first, with the cosine.
pub type Lists = HashMap<i64, Vec<(i64, f32)>>;

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The [`PER_NOTE`] notes of `all` most like note `id`.
pub fn best(id: i64, all: &HashMap<i64, Vec<f32>>) -> Vec<(i64, f32)> {
    let Some(v) = all.get(&id) else {
        return Vec::new();
    };
    let mut out: Vec<(i64, f32)> = all
        .iter()
        .filter(|(o, _)| **o != id)
        .map(|(o, w)| (*o, dot(v, w)))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.truncate(PER_NOTE);
    out
}

/// Bring `lists` up to date after the notes `changed` changed (or went away);
/// the notes whose list is new, and the notes gone.
pub fn update(lists: &mut Lists, changed: &HashSet<i64>, all: &HashMap<i64, Vec<f32>>) -> Vec<i64> {
    let mut redo: HashSet<i64> = HashSet::new();
    for x in changed {
        if all.contains_key(x) {
            redo.insert(*x);
        } else {
            lists.remove(x);
        }
    }
    for (y, list) in lists.iter() {
        if redo.contains(y) || !all.contains_key(y) {
            continue;
        }
        let floor = if list.len() < PER_NOTE {
            f32::MIN
        } else {
            list.last().map_or(f32::MIN, |l| l.1)
        };
        let touched = changed.iter().any(|x| {
            list.iter().any(|(o, _)| o == x)
                || all
                    .get(x)
                    .zip(all.get(y))
                    .is_some_and(|(a, b)| dot(a, b) > floor)
        });
        if touched {
            redo.insert(*y);
        }
    }
    let mut out: Vec<i64> = redo.into_iter().collect();
    out.sort_unstable();
    for id in &out {
        lists.insert(*id, best(*id, all));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> Vec<f32> {
        let n = (x * x + y * y).sqrt();
        vec![x / n, y / n]
    }

    // FR-mem-36
    #[test]
    fn only_a_changed_note_and_the_lists_it_enters_are_worked_out() {
        let mut all: HashMap<i64, Vec<f32>> = HashMap::new();
        for (id, x, y) in [(1, 1.0, 0.0), (2, 0.9, 0.1), (3, 0.0, 1.0)] {
            all.insert(id, v(x, y));
        }
        let mut lists = Lists::new();
        let first: HashSet<i64> = all.keys().copied().collect();
        assert_eq!(update(&mut lists, &first, &all), vec![1, 2, 3]);
        assert_eq!(lists[&1][0].0, 2);
        // a new note near 3: its own list and the lists with room are redone
        all.insert(4, v(0.1, 0.9));
        let redone = update(&mut lists, &HashSet::from([4]), &all);
        assert!(redone.contains(&4) && redone.contains(&3));
        assert_eq!(lists[&3][0].0, 4);
        // a note gone leaves every list
        all.remove(&2);
        update(&mut lists, &HashSet::from([2]), &all);
        assert!(!lists.contains_key(&2));
        assert!(lists.values().all(|l| l.iter().all(|(o, _)| *o != 2)));
        assert!(best(99, &all).is_empty());
    }
}
