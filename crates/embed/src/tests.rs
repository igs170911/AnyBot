//! Unit tests for `embed`.
use std::sync::Arc;

use anybot_update::test_support::{FakeServer, sha256_hex};
use prost::Message;
use tract_onnx::pb;

use super::*;

const WORDS: [&str; 6] = ["[UNK]", "phone", "number", "cat", "vaccine", "coffee"];

/// A tokenizer that splits on spaces and knows [`WORDS`].
fn tokenizer() -> Vec<u8> {
    let vocab: Vec<String> = WORDS
        .iter()
        .enumerate()
        .map(|(i, w)| format!("\"{w}\": {i}"))
        .collect();
    format!(
        r#"{{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,
        "pre_tokenizer":{{"type":"Whitespace"}},"post_processor":null,"decoder":null,
        "model":{{"type":"WordLevel","vocab":{{{}}},"unk_token":"[UNK]"}}}}"#,
        vocab.join(",")
    )
    .into_bytes()
}

fn input(name: &str, elem: i32, dims: &[&str]) -> pb::ValueInfoProto {
    use pb::tensor_shape_proto::{Dimension, dimension};
    pb::ValueInfoProto {
        name: name.to_owned(),
        r#type: Some(pb::TypeProto {
            value: Some(pb::type_proto::Value::TensorType(pb::type_proto::Tensor {
                elem_type: elem,
                shape: Some(pb::TensorShapeProto {
                    dim: dims
                        .iter()
                        .map(|d| Dimension {
                            value: Some(dimension::Value::DimParam((*d).to_owned())),
                            ..Default::default()
                        })
                        .collect(),
                }),
            })),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// An ONNX model whose token vectors are rows of a table: "phone" and
/// "number" point the same way, "cat" and "vaccine" another, "coffee" a third.
fn model() -> Vec<u8> {
    model_of("position_ids", "input_ids")
}

/// The same, with a third input called `third`; the table is read by `by` ("" leaves the model without tokens:
/// it answers with the table itself).
fn model_of(third: &str, by: &str) -> Vec<u8> {
    let rows: [[f32; 3]; 6] = [
        [0.1, 0.1, 0.1],
        [1.0, 0.1, 0.0],
        [0.9, 0.2, 0.0],
        [0.0, 1.0, 0.1],
        [0.1, 0.9, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let table = pb::TensorProto {
        name: "table".into(),
        dims: vec![6, 3],
        data_type: 1,
        float_data: rows.iter().flatten().copied().collect(),
        ..Default::default()
    };
    let gather = pb::NodeProto {
        input: if by.is_empty() {
            vec!["table".into()]
        } else {
            vec!["table".into(), by.into()]
        },
        output: vec!["hidden".into()],
        op_type: if by.is_empty() { "Identity" } else { "Gather" }.into(),
        ..Default::default()
    };
    let ids = ["batch_size", "sequence_length"];
    let graph = pb::GraphProto {
        node: vec![gather],
        name: "tiny".into(),
        initializer: vec![table],
        input: vec![
            input("input_ids", 7, &ids),
            input("attention_mask", 7, &ids),
            input(third, 7, &ids),
        ],
        output: vec![input(
            "hidden",
            1,
            if by.is_empty() {
                &["words", "dim"]
            } else {
                &["batch_size", "sequence_length", "dim"]
            },
        )],
        ..Default::default()
    };
    pb::ModelProto {
        ir_version: 8,
        opset_import: vec![pb::OperatorSetIdProto {
            domain: String::new(),
            version: 13,
        }],
        graph: Some(graph),
        ..Default::default()
    }
    .encode_to_vec()
}

fn spec(base: &str, model: &[u8], tok: &[u8]) -> ModelSpec {
    let file = |name: &str, bytes: &[u8]| ModelFile {
        name: name.to_owned(),
        url: format!("{base}/m/{name}"),
        sha256: sha256_hex(bytes),
        size: bytes.len() as u64,
    };
    ModelSpec {
        name: "tiny".into(),
        files: vec![file("model.onnx", model), file("tokenizer.json", tok)],
        pool: Pool::Mean,
        query_prefix: "coffee ".into(),
        max_tokens: 8,
    }
}

async fn served() -> (FakeServer, ModelSpec) {
    let srv = FakeServer::start().await.unwrap();
    let (m, t) = (model(), tokenizer());
    srv.put("/m/model.onnx", m.clone());
    srv.put("/m/tokenizer.json", t.clone());
    let s = spec(&srv.base, &m, &t);
    (srv, s)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// FR-mem-10
#[tokio::test]
async fn the_model_is_fetched_once_then_turns_text_into_unit_vectors() {
    let (srv, spec) = served().await;
    let data = anybot_store::scratch::dir("embed-tests", "fetch");
    let e = LocalEmbedder::with_spec(&data, spec.clone());
    assert_eq!(e.state(), EmbedState::Missing);
    assert!(
        e.embed(vec!["cat".into()], false).await.is_err(),
        "not ready yet"
    );
    e.prepare().await.unwrap();
    assert_eq!(e.state(), EmbedState::Ready);
    assert_eq!(e.model(), "tiny");
    assert!(data.join("models/tiny/model.onnx").is_file());
    let v = e
        .embed(
            vec!["phone".into(), "number".into(), "cat vaccine".into()],
            false,
        )
        .await
        .unwrap();
    assert_eq!(v.len(), 3);
    for x in &v {
        assert!((dot(x, x) - 1.0).abs() < 1e-5);
    }
    assert!(
        dot(&v[0], &v[1]) > dot(&v[0], &v[2]),
        "near meaning is nearer"
    );
    // a question gets the prefix ("coffee"), so it moves towards coffee
    let q = e.embed(vec!["phone".into()], true).await.unwrap();
    assert!(dot(&q[0], &v[0]) < 0.99);
    // a second embedder on the same folder finds the files and does not download
    let hits = srv.hits().len();
    let again = LocalEmbedder::with_spec(&data, spec);
    again.prepare().await.unwrap();
    assert_eq!(srv.hits().len(), hits);
}

// FR-mem-10
#[tokio::test]
async fn a_changed_file_is_refused_and_says_why() {
    let (srv, spec) = served().await;
    srv.put("/m/model.onnx", b"not the model".to_vec());
    let data = anybot_store::scratch::dir("embed-tests", "bad");
    let e = Arc::new(LocalEmbedder::with_spec(&data, spec));
    assert!(e.prepare().await.is_err());
    assert!(matches!(e.state(), EmbedState::Failed(_)));
    assert!(!data.join("models/tiny/model.onnx").exists());
}

// FR-mem-10
#[tokio::test]
async fn a_file_that_is_not_a_model_does_not_load() {
    let srv = FakeServer::start().await.unwrap();
    let (m, t) = (b"garbage".to_vec(), tokenizer());
    srv.put("/m/model.onnx", m.clone());
    srv.put("/m/tokenizer.json", t.clone());
    let data = anybot_store::scratch::dir("embed-tests", "garbage");
    let e = LocalEmbedder::with_spec(&data, spec(&srv.base, &m, &t));
    let err = e.ready().await.unwrap_err();
    assert!(matches!(err, Error::Load(_)), "{err}");
    assert!(format!("{e:?}").contains("tiny"));
}

fn loaded(name: &str, model: &[u8]) -> Result<Loaded> {
    let dir = anybot_store::scratch::dir("embed-tests", name);
    std::fs::write(dir.join("model.onnx"), model).unwrap();
    std::fs::write(dir.join("tokenizer.json"), tokenizer()).unwrap();
    Loaded::load(&dir, &spec("", model, &tokenizer()))
}

// FR-mem-10
#[test]
fn a_text_without_words_or_a_model_of_another_shape_is_an_error_not_a_wrong_vector() {
    let good = loaded("words", &model_of("token_type_ids", "input_ids")).unwrap();
    assert_eq!(good.embed("cat").unwrap().len(), 3);
    assert_eq!(format!("{good:?}"), "Loaded");
    let e = good.embed("").unwrap_err();
    assert!(e.to_string().contains("no tokens"), "{e}");
    let odd = loaded("shape", &model_of("token_type_ids", "")).and_then(|m| m.embed("cat"));
    assert!(matches!(&odd, Err(Error::Load(_))), "{odd:?}");
}

// FR-mem-10
#[test]
fn the_built_in_model_says_from_where_on_two_texts_have_to_do_with_each_other() {
    let e = LocalEmbedder::new(std::path::Path::new("nowhere"));
    assert!(e.unrelated_below().is_some_and(|b| b > 0.0 && b < 1.0));
}

// FR-mem-10: the real model from Hugging Face (free, about 95 MB the first time)
#[tokio::test]
#[ignore = "downloads the real model; make check-all runs it"]
async fn real_bge_small_zh_puts_paraphrases_close() {
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/embed-real");
    let e = LocalEmbedder::new(&data);
    e.prepare().await.unwrap();
    let p = e
        .embed(
            vec![
                "王小明的手機是 0912-345-678".into(),
                "每天早上喝手沖咖啡，水溫 92 度".into(),
            ],
            false,
        )
        .await
        .unwrap();
    let q = e.embed(vec!["小明的電話幾號".into()], true).await.unwrap();
    assert_eq!(p[0].len(), 512);
    assert!(dot(&q[0], &p[0]) > dot(&q[0], &p[1]));
}
