//! Running a loaded model: text to tokens, tokens through the ONNX graph, token vectors to one unit vector.

use std::path::Path;
use std::sync::Arc;

use tokenizers::Tokenizer;
use tract_onnx::prelude::*;

use crate::spec::{ModelSpec, Pool};
use crate::{Error, Result};

/// A model ready to run; shared by the threads that embed.
pub struct Loaded {
    plan: Arc<TypedRunnableModel>,
    tok: Tokenizer,
    inputs: Vec<String>,
    pool: Pool,
    max: usize,
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loaded")
    }
}

fn load_err(e: impl std::fmt::Display) -> Error {
    Error::Load(e.to_string())
}

impl Loaded {
    /// Load `model.onnx` and `tokenizer.json` from `dir`. The inputs are
    /// `[batch_size, sequence_length]` token tables, as Hugging Face's ONNX
    /// exports name them; only the first output (the token vectors) is kept.
    pub fn load(dir: &Path, spec: &ModelSpec) -> Result<Self> {
        let mut m = tract_onnx::onnx()
            .model_for_path(dir.join("model.onnx"))
            .map_err(load_err)?;
        let inputs: Vec<String> = m
            .input_outlets()
            .map_err(load_err)?
            .iter()
            .map(|o| m.node(o.node).name.clone())
            .collect();
        let first = *m
            .output_outlets()
            .map_err(load_err)?
            .first()
            .ok_or_else(|| Error::Load("no output".into()))?;
        m.select_output_outlets(&[first]).map_err(load_err)?;
        let b = m.sym("batch_size");
        let s = m.sym("sequence_length");
        for i in 0..inputs.len() {
            m = m
                .with_input_fact(i, i64::fact(tract_onnx::tract_core::dims!(b, s)).into())
                .map_err(load_err)?;
        }
        let plan = m
            .into_optimized()
            .map_err(load_err)?
            .into_runnable()
            .map_err(load_err)?;
        let tok = Tokenizer::from_file(dir.join("tokenizer.json")).map_err(load_err)?;
        Ok(Self {
            plan,
            tok,
            inputs,
            pool: spec.pool,
            max: spec.max_tokens,
        })
    }

    fn table(&self, name: &str, ids: &[i64]) -> Result<TValue> {
        let n = ids.len();
        let v: Vec<i64> = if name.contains("input_ids") {
            ids.to_vec()
        } else if name.contains("attention_mask") {
            vec![1; n]
        } else if name.contains("position_ids") {
            (0..i64::try_from(n).unwrap_or(i64::MAX)).collect()
        } else {
            vec![0; n]
        };
        let a = tract_ndarray::Array2::from_shape_vec((1, n), v).map_err(load_err)?;
        Ok(a.into_tensor().into_tvalue())
    }

    /// The unit vector of `text`.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let enc = self.tok.encode(text, true).map_err(load_err)?;
        let mut ids: Vec<i64> = enc.get_ids().iter().map(|&i| i64::from(i)).collect();
        ids.truncate(self.max);
        if ids.is_empty() {
            return Err(Error::Load("no tokens".into()));
        }
        let inputs: TVec<TValue> = self
            .inputs
            .iter()
            .map(|n| self.table(n, &ids))
            .collect::<Result<_>>()?;
        let out = self.plan.run(inputs).map_err(load_err)?;
        let first = out.first().ok_or_else(|| Error::Load("no output".into()))?;
        let h = first.to_plain_array_view::<f32>().map_err(load_err)?;
        let shape = h.shape();
        if shape.len() != 3 || shape[1] == 0 {
            return Err(Error::Load(format!("output shape {shape:?}")));
        }
        let (n, dim) = (shape[1], shape[2]);
        let mut v = vec![0f32; dim];
        let rows = match self.pool {
            Pool::First => 1,
            Pool::Mean => n,
        };
        for t in 0..rows {
            for (j, x) in v.iter_mut().enumerate() {
                *x += h[[0, t, j]];
            }
        }
        Ok(unit(v))
    }
}

/// `v` scaled to length 1 (a zero vector stays zero).
pub fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        v.iter_mut().for_each(|x| *x /= norm);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_vectors_have_length_one() {
        let v = unit(vec![3.0, 4.0]);
        assert!((v[0] - 0.6).abs() < 1e-6 && (v[1] - 0.8).abs() < 1e-6);
        assert_eq!(unit(vec![0.0, 0.0]), vec![0.0, 0.0]);
    }
}
