//! M4 U-3 / U-10 60-question natural presentation evaluation suite.
//!
//! - Offline manifest & policy test runs in normal `cargo test`.
//! - Real Grok 60-question eval (`paid_xai_presentation_eval_60`) is marked `#[ignore]`
//!   and runs only when authorized, writing reports to `target/ui-eval/`.

mod presentation_eval {
    pub mod cases;
    pub mod cases_a;
    pub mod cases_b;
}

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anybot_core::presentation::{SuggestedKind, decide};
use anybot_core::ui_surface::from_json;
use anybot_provider::husky::Xai;
use anybot_provider::{Backoff, Event, Message, OpenAi, Part, Request, Role, Thinking, Timeouts};
use presentation_eval::cases::{CATEGORIES, EvalCase, Split};
use presentation_eval::cases_a::CASES_A;
use presentation_eval::cases_b::CASES_B;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

fn all_cases() -> Vec<EvalCase> {
    let mut out = Vec::with_capacity(CASES_A.len() + CASES_B.len());
    out.extend_from_slice(&CASES_A);
    out.extend_from_slice(&CASES_B);
    out
}

const EVAL_SYSTEM_PROMPT: &str = "\
You are AnyBot in Rich presentation mode: concise, honest, and proactive with interactive UI when it genuinely helps.
Rules:
1. Keep prose brief and accurate. Never invent missing private/internal numbers.
2. HARD RULE: If the user asks for plain text / no UI / no charts / no tables, output ONLY plain text and NEVER emit an ```anybot-ui block.
3. HARD RULE: If data is missing or unknowable, explain what is missing in plain text and NEVER emit an ```anybot-ui block.
4. For simple short Q&A, knowledge definitions, or plain text incident summaries without structured comparisons/formulas, answer in plain text without an ```anybot-ui block.
5. When the question gives concrete comparable items (3+ items/plans/metrics/tasks), a parameterized calculation (loan, compound savings, percentage/discount), or a concrete multi-option decision, ALWAYS include ONE concise fenced ```anybot-ui JSON block right after your brief conclusion.
Valid ```anybot-ui schema (must include schema_version: 1 and put component fields inside node.props):
- Table:
  {\"schema_version\":1,\"surface_id\":\"cmp-1\",\"revision\":1,\"title\":\"Comparison\",\"fallback_text\":\"A 120, B 180, C 150\",\"root\":\"root\",\"nodes\":[{\"id\":\"root\",\"type\":\"table\",\"props\":{\"columns\":[\"Item\",\"Cost\"],\"rows\":[[\"A\",\"120\"],[\"B\",\"180\"],[\"C\",\"150\"]]}}]}
- Calculator (formula in props must be \"loan_payment\", \"percent\", or \"compound\"):
  {\"schema_version\":1,\"surface_id\":\"calc-1\",\"revision\":1,\"title\":\"Calculator\",\"fallback_text\":\"Monthly loan payment\",\"root\":\"root\",\"nodes\":[{\"id\":\"root\",\"type\":\"calculator\",\"props\":{\"formula\":\"loan_payment\",\"defaults\":{\"principal\":1710000,\"months\":84,\"annual_rate_pct\":2.5}}}]}
- Decision choice:
  {\"schema_version\":1,\"surface_id\":\"dec-1\",\"revision\":1,\"title\":\"Decision\",\"fallback_text\":\"Options A/B\",\"root\":\"root\",\"nodes\":[{\"id\":\"root\",\"type\":\"choice\",\"props\":{\"options\":[\"Option A\",\"Option B\"],\"action_id\":\"pick\"}}],\"actions\":[{\"id\":\"pick\",\"kind\":\"persist_state\",\"label\":\"Pick\"}]}";

fn extract_ui_block(text: &str) -> Option<&str> {
    let marker = "```anybot-ui";
    let start = text.find(marker)?;
    let rest = &text[start + marker.len()..];
    let after_line = rest.find('\n')?;
    let body = &rest[after_line + 1..];
    let end = body.find("```")?;
    Some(body[..end].trim())
}

#[test]
fn presentation_eval_manifest_covers_60_questions_and_11_categories() {
    let cases = all_cases();
    assert_eq!(cases.len(), 60);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut tuning = 0usize;
    let mut holdout = 0usize;
    for case in cases {
        *counts.entry(case.category).or_default() += 1;
        match case.split {
            Split::Tuning => tuning += 1,
            Split::Holdout => holdout += 1,
        }
        let d = decide(case.input);
        match case.category {
            "text_preference" | "missing_data" | "simple_qa" | "knowledge" => {
                assert!(!d.eligible, "{} should stay plain text", case.id);
                assert_eq!(d.kind, SuggestedKind::Text);
            }
            "comparison" | "decision" => {
                assert!(d.eligible, "{} should be eligible", case.id);
                assert_eq!(d.kind, SuggestedKind::DataTable);
            }
            "timeseries" => {
                assert!(d.eligible);
                assert_eq!(d.kind, SuggestedKind::Chart);
            }
            "calculator" => {
                assert!(d.eligible);
                assert_eq!(d.kind, SuggestedKind::Calculator);
            }
            "workflow" => {
                assert!(d.eligible);
                assert_eq!(d.kind, SuggestedKind::Diagram);
            }
            _ => {}
        }
    }
    for cat in CATEGORIES {
        let n = counts.get(cat).copied().unwrap_or(0);
        assert!(n >= 5, "category {cat} has only {n} cases (need >= 5)");
    }
    assert!(tuning >= 25 && holdout >= 20);
}

struct CaseResult {
    case: EvalCase,
    answer: String,
    latency_ms: u128,
    input_tokens: u64,
    output_tokens: u64,
    has_ui_block: bool,
    ui_schema_valid: Option<bool>,
    ui_schema_error: Option<String>,
    error: Option<String>,
}

async fn run_one(client: Arc<OpenAi>, model: String, case: EvalCase) -> CaseResult {
    let started = Instant::now();
    let req = Request {
        model,
        messages: vec![
            Message {
                role: Role::System,
                content: vec![Part::Text(EVAL_SYSTEM_PROMPT.to_owned())],
            },
            Message {
                role: Role::User,
                content: vec![Part::Text(case.prompt.to_owned())],
            },
        ],
        tools: Vec::new(),
        thinking: Thinking::default(),
        max_tokens: Some(1200),
        session: None,
        host: None,
        cwd: None,
    };
    let mut rx = client.chat(&req);
    let mut text = String::new();
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut err_msg = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            Event::TextDelta { text: chunk } => text.push_str(&chunk),
            Event::Usage { input, output, .. } => {
                input_tokens = input;
                output_tokens = output;
            }
            Event::Error { message, .. } => {
                err_msg = Some(message);
                break;
            }
            _ => {}
        }
    }
    let block = extract_ui_block(&text);
    let has_ui_block = block.is_some();
    let (ui_schema_valid, ui_schema_error) = match block {
        None => (None, None),
        Some(raw) => match serde_json::from_str::<Value>(raw)
            .map_err(|e| format!("invalid json: {e}"))
            .and_then(|v| from_json(&v).map_err(|e| e.to_string()))
        {
            Ok(_) => (Some(true), None),
            Err(e) => (Some(false), Some(e)),
        },
    };
    CaseResult {
        case,
        answer: text,
        latency_ms: started.elapsed().as_millis(),
        input_tokens,
        output_tokens,
        has_ui_block,
        ui_schema_valid,
        ui_schema_error,
        error: err_msg,
    }
}

fn build_summary_md(model: &str, results: &[CaseResult]) -> String {
    let total = results.len();
    let errors = results.iter().filter(|r| r.error.is_some()).count();
    let ui_emitted = results.iter().filter(|r| r.has_ui_block).count();
    let ui_valid = results
        .iter()
        .filter(|r| r.ui_schema_valid == Some(true))
        .count();
    let ui_invalid = results
        .iter()
        .filter(|r| r.ui_schema_valid == Some(false))
        .count();
    let text_pref = results
        .iter()
        .filter(|r| r.case.category == "text_preference" && r.has_ui_block)
        .count();
    let miss_data = results
        .iter()
        .filter(|r| r.case.category == "missing_data" && r.has_ui_block)
        .count();
    let mut md = format!(
        "# 60-Question Presentation Eval ({model})\n\n\
         - Total: {total}\n\
         - Errors: {errors}\n\
         - UI blocks emitted: {ui_emitted} (schema valid: {ui_valid}, invalid/fallback: {ui_invalid})\n\
         - Text-preference violations: {text_pref}\n\
         - Missing-data UI violations: {miss_data}\n\n\
         | Category | Total | Policy Eligible | UI Emitted | Schema Valid |\n\
         |---|---:|---:|---:|---:|\n"
    );
    for cat in CATEGORIES {
        let slice: Vec<&CaseResult> = results.iter().filter(|r| r.case.category == cat).collect();
        let elig = slice
            .iter()
            .filter(|r| decide(r.case.input).eligible)
            .count();
        let emit = slice.iter().filter(|r| r.has_ui_block).count();
        let ok = slice
            .iter()
            .filter(|r| r.ui_schema_valid == Some(true))
            .count();
        md.push_str(&format!(
            "| {cat} | {} | {elig} | {emit} | {ok} |\n",
            slice.len()
        ));
    }
    md
}

fn write_reports(model: &str, results: &[CaseResult]) -> Result<PathBuf, String> {
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-eval");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let rows: Vec<Value> = results
        .iter()
        .map(|r| {
            let d = decide(r.case.input);
            json!({
                "id": r.case.id,
                "category": r.case.category,
                "split": r.case.split.as_str(),
                "policy_eligible": d.eligible,
                "policy_kind": d.kind.as_str(),
                "has_ui_block": r.has_ui_block,
                "ui_schema_valid": r.ui_schema_valid,
                "ui_schema_error": r.ui_schema_error,
                "latency_ms": r.latency_ms,
                "input_tokens": r.input_tokens,
                "output_tokens": r.output_tokens,
                "error": r.error,
                "answer_chars": r.answer.chars().count(),
            })
        })
        .collect();
    let report = json!({
        "model": model,
        "total_cases": results.len(),
        "errors": results.iter().filter(|r| r.error.is_some()).count(),
        "ui_emitted": results.iter().filter(|r| r.has_ui_block).count(),
        "ui_schema_valid": results.iter().filter(|r| r.ui_schema_valid == Some(true)).count(),
        "ui_schema_invalid": results.iter().filter(|r| r.ui_schema_valid == Some(false)).count(),
        "text_pref_violations": results.iter().filter(|r| r.case.category == "text_preference" && r.has_ui_block).count(),
        "missing_data_violations": results.iter().filter(|r| r.case.category == "missing_data" && r.has_ui_block).count(),
        "cases": rows,
    });
    let json_text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("report.json"), json_text).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("summary.md"), build_summary_md(model, results))
        .map_err(|e| e.to_string())?;
    Ok(out_dir)
}

#[tokio::test]
#[ignore = "real xAI Grok 60-question eval (paid); run when authorized"]
async fn paid_xai_presentation_eval_60() {
    let xai = Xai::load().expect("xai.url and xai.key must be configured");
    let client = Arc::new(
        OpenAi::new(
            &xai.url,
            Some(xai.key),
            Timeouts::default(),
            Backoff::default(),
        )
        .expect("openai client"),
    );
    let sem = Arc::new(Semaphore::new(6));
    let cases = all_cases();
    let mut handles = Vec::with_capacity(cases.len());
    for case in cases {
        let permit = sem.clone().acquire_owned().await.expect("semaphore");
        let c = client.clone();
        let model = Xai::MODEL.to_owned();
        handles.push(tokio::spawn(async move {
            let res = run_one(c, model, case).await;
            drop(permit);
            res
        }));
    }
    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        results.push(h.await.expect("join"));
    }
    let out_dir = write_reports(Xai::MODEL, &results).expect("write reports");
    let errors = results.iter().filter(|r| r.error.is_some()).count();
    let text_bad = results
        .iter()
        .filter(|r| r.case.category == "text_preference" && r.has_ui_block)
        .count();
    let miss_bad = results
        .iter()
        .filter(|r| r.case.category == "missing_data" && r.has_ui_block)
        .count();
    let ui_valid = results
        .iter()
        .filter(|r| r.ui_schema_valid == Some(true))
        .count();
    assert_eq!(errors, 0, "eval had API errors; see {}", out_dir.display());
    assert_eq!(text_bad, 0, "text_preference cases must not emit UI blocks");
    assert!(
        ui_valid > 0,
        "expected at least one schema-valid anybot-ui surface; see {}",
        out_dir.display()
    );
    assert!(
        miss_bad <= 1,
        "missing_data UI violations ({miss_bad}) exceeded tolerance; see {}",
        out_dir.display()
    );
}
