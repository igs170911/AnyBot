//! The vectors of search by meaning in memory: one row of int8 values per chunk, compared with a question, and averaged per note.

use std::collections::HashMap;

/// `v` as little-endian bytes, the way the database keeps it.
pub fn encode(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Bytes from [`encode`] back to numbers.
pub fn decode(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

pub(super) fn quantize(v: &[f32]) -> (Vec<i8>, f32) {
    let m = v.iter().fold(0f32, |a, x| a.max(x.abs()));
    if m == 0.0 {
        return (vec![0; v.len()], 0.0);
    }
    // the values are within ±127 after the division, so the cast keeps them
    let q = v.iter().map(|x| (x / m * 127.0).round() as i8).collect();
    (q, m / 127.0)
}

fn dot(a: &[i8], b: &[i8]) -> i32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| i32::from(*a) * i32::from(*b))
        .sum()
}

/// The vectors in memory: one row of `dim` int8 values per chunk.
#[derive(Debug, Default)]
pub(super) struct Index {
    pub(super) model: String,
    dim: usize,
    pub(super) ids: Vec<i64>,
    notes: Vec<i64>,
    data: Vec<i8>,
    scale: Vec<f32>,
}

impl Index {
    /// An empty index for vectors of `model`.
    pub(super) fn of(model: &str) -> Self {
        Self {
            model: model.to_owned(),
            ..Self::default()
        }
    }

    pub(super) fn push(&mut self, id: i64, note: i64, v: &[f32]) {
        if self.dim == 0 {
            self.dim = v.len();
        }
        if v.len() != self.dim {
            return;
        }
        let (q, s) = quantize(v);
        self.ids.push(id);
        self.notes.push(note);
        self.data.extend(q);
        self.scale.push(s);
    }

    /// The `k` rows most like `v`, most alike first, with the cosine.
    pub(super) fn nearest(
        &self,
        v: &[f32],
        k: usize,
        skip: &dyn Fn(i64) -> bool,
    ) -> Vec<(i64, f32)> {
        if self.dim == 0 || v.len() != self.dim || k == 0 {
            return Vec::new();
        }
        let (q, qs) = quantize(v);
        let mut best: Vec<(f32, i64)> = Vec::with_capacity(k + 1);
        for (i, row) in self.data.chunks_exact(self.dim).enumerate() {
            let s = dot(row, &q) as f32 * self.scale[i] * qs;
            if (best.len() == k && s <= best[k - 1].0) || skip(self.notes[i]) {
                continue;
            }
            let at = best.partition_point(|b| b.0 >= s);
            best.insert(at, (s, self.ids[i]));
            best.truncate(k);
        }
        best.into_iter().map(|(s, id)| (id, s)).collect()
    }

    /// The cosine of `v` with each of the rows `ids` that are here.
    pub(super) fn cosines(&self, v: &[f32], ids: &[i64]) -> HashMap<i64, f32> {
        if self.dim == 0 || v.len() != self.dim || ids.is_empty() {
            return HashMap::new();
        }
        let (q, qs) = quantize(v);
        self.data
            .chunks_exact(self.dim)
            .enumerate()
            .filter(|(i, _)| ids.contains(&self.ids[*i]))
            .map(|(i, row)| (self.ids[i], dot(row, &q) as f32 * self.scale[i] * qs))
            .collect()
    }

    /// The average vector of every note's chunks (FR-mem-32, 36), and the chunks each note has.
    pub(super) fn notes(&self) -> (HashMap<i64, Vec<f32>>, HashMap<i64, Vec<i64>>) {
        let mut sums: HashMap<i64, Vec<f32>> = HashMap::new();
        let mut sigs: HashMap<i64, Vec<i64>> = HashMap::new();
        for (i, row) in self.data.chunks_exact(self.dim.max(1)).enumerate() {
            let sum = sums
                .entry(self.notes[i])
                .or_insert_with(|| vec![0f32; self.dim]);
            for (s, x) in sum.iter_mut().zip(row) {
                *s += f32::from(*x) * self.scale[i];
            }
            sigs.entry(self.notes[i]).or_default().push(self.ids[i]);
        }
        let all = sums.into_iter().map(|(n, v)| (n, unit(v))).collect();
        sigs.values_mut().for_each(|v| v.sort_unstable());
        (all, sigs)
    }
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors_go_to_bytes_and_back() {
        let v = vec![0.5f32, -0.25, 1.0];
        assert_eq!(decode(&encode(&v)), v);
        assert_eq!(quantize(&[0.0, 0.0]), (vec![0, 0], 0.0));
    }

    // FR-mem-14
    #[test]
    fn the_nearest_rows_come_first_and_skipped_notes_stay_out() {
        let mut i = Index::of("m");
        i.push(1, 10, &[1.0, 0.0]);
        i.push(2, 20, &[0.0, 1.0]);
        i.push(3, 30, &[0.7, 0.7]);
        i.push(4, 40, &[1.0, 0.0, 0.0]);
        let near = i.nearest(&[1.0, 0.0], 2, &|_| false);
        assert_eq!(near.iter().map(|n| n.0).collect::<Vec<_>>(), vec![1, 3]);
        let skip = i.nearest(&[1.0, 0.0], 1, &|n| n == 10);
        assert_eq!(skip[0].0, 3);
        assert!(i.nearest(&[1.0], 2, &|_| false).is_empty());
        let (all, sigs) = i.notes();
        assert_eq!(all.len(), 3);
        assert_eq!(sigs[&10], vec![1]);
    }
}
