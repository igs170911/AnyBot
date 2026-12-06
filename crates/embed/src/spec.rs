//! Which embedding model AnyBot brings: where its files come from, their checksums and how it reads text (#66).

/// How the token vectors become one vector for the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    /// The first token's vector (BERT's `[CLS]`), as BGE models do.
    First,
    /// The average of all tokens' vectors, as E5 models do.
    Mean,
}

/// One file of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFile {
    /// Name in the model's folder.
    pub name: String,
    /// Where to get it (a pinned revision).
    pub url: String,
    /// Lower-case hex SHA-256.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
}

/// An embedding model: its files and how it is run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSpec {
    /// Name stored next to every vector it makes; also its folder's name.
    pub name: String,
    /// `model.onnx` and `tokenizer.json`.
    pub files: Vec<ModelFile>,
    /// How token vectors become one.
    pub pool: Pool,
    /// Put before a question (not before a passage).
    pub query_prefix: String,
    /// Longest input, in tokens.
    pub max_tokens: usize,
}

/// The pinned Hugging Face revision of the ONNX export of BAAI's bge-small-zh-v1.5 (MIT).
const BGE_BASE: &str = "https://huggingface.co/Xenova/bge-small-zh-v1.5/resolve/75c43b069aac4d136ba6bc1122f995fedcfd2781";

/// The built-in model (#66: 94% on the exam, 95 MB, about 200 MB of memory):
/// bge-small-zh-v1.5 in fp32 (tract runs fp32 fast; its int8 path is not).
pub fn bge_small_zh() -> ModelSpec {
    ModelSpec {
        name: "bge-small-zh-v1.5".to_owned(),
        files: vec![
            ModelFile {
                name: "model.onnx".to_owned(),
                url: format!("{BGE_BASE}/onnx/model.onnx"),
                sha256: "69a0b846f4f116b5e6aabf9546ea6754d02264f3211a13a1bd69b31b8040749a"
                    .to_owned(),
                size: 94_851_877,
            },
            ModelFile {
                name: "tokenizer.json".to_owned(),
                url: format!("{BGE_BASE}/tokenizer.json"),
                sha256: "48cea5d44424912a6fd1ea647bf4fe50b55ab8b1e5879c3275f80e339e8fae26"
                    .to_owned(),
                size: 439_125,
            },
        ],
        pool: Pool::First,
        // the instruction BGE's authors give for short questions looking for passages
        query_prefix: "为这个句子生成表示以用于检索相关文章：".to_owned(),
        max_tokens: 512,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mem-10
    #[test]
    fn the_built_in_model_is_pinned() {
        let s = bge_small_zh();
        assert_eq!(s.files.len(), 2);
        for f in &s.files {
            assert!(f.url.contains("75c43b069aac4d136ba6bc1122f995fedcfd2781"));
            assert_eq!(f.sha256.len(), 64);
            assert!(f.size > 0);
        }
        assert_eq!(s.pool, Pool::First);
    }
}
