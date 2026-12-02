//! `GET /api/providers/templates`: prefilled services and the external agents.

use axum::Json;
use serde_json::{Value, json};

use super::installed;

/// Only prefill name, address and protocol; the user can change all of it.
pub(super) async fn templates() -> Json<Value> {
    let programs: Vec<&str> = anybot_core::AGENTS.iter().map(|a| a.program).collect();
    let installed =
        installed::flags(&programs, |n| async move { installed::on_path(&n).await }).await;
    let t = |name: &str, base_url: &str, protocol: &str| json!({ "name": name, "base_url": base_url, "protocol": protocol });
    Json(json!({ "templates": [
        t("OpenAI", "https://api.openai.com/v1", "openai"),
        t("Claude", "https://api.anthropic.com", "anthropic"),
        t("xAI", "https://api.x.ai/v1", "openai"),
        t("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "openai"),
        t("OpenRouter", "https://openrouter.ai/api/v1", "openai"),
        t("Ollama", "http://<host>:11434/v1", "openai"),
        t("Custom", "", "openai"),
    ], "agents": anybot_core::AGENTS.iter().zip(installed).map(|(a, installed)| json!({
        "kind": a.id, "name": a.name, "command": a.command,
        "program": a.program, "login": a.login, "downloads": a.downloads, "installed": installed,
    })).collect::<Vec<_>>() }))
}
