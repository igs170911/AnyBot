//! `web_search`: look something up on the web. With an Exa key in the vault it
//! asks Exa; without one (or when Exa fails) it reads a search page in the
//! Bot's own browser. Only the results are read here: the pages they point to
//! go through `web_fetch` or `browser`, and the gate.

use std::time::Duration;

use anybot_store::Use;
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::pool::Browser;
use crate::words;

/// The name of the command key that holds the Exa key.
pub const EXA_KEY_NAME: &str = "EXA_API_KEY";
/// Results asked for when the model does not say.
const DEFAULT_COUNT: u64 = 8;
/// Most results.
const MAX_COUNT: u64 = 10;
/// Most characters of one result's summary.
const SNIPPET_CHARS: usize = 500;
/// How long Exa may take.
const EXA_TIME: Duration = Duration::from_secs(20);
/// How long the search page has to load.
const PAGE_WAIT: Duration = Duration::from_secs(12);

/// Where searches go.
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// Exa's address.
    pub exa: String,
    /// The search page read in the browser (`/html/?q=` is added).
    pub page: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            exa: "https://api.exa.ai".to_owned(),
            page: "https://html.duckduckgo.com".to_owned(),
        }
    }
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Its title.
    pub title: String,
    /// Its address.
    pub url: String,
    /// Its date, when known.
    pub date: String,
    /// A few lines of what it says.
    pub snippet: String,
}

/// The tool.
pub struct WebSearch {
    browser: Browser,
}

impl WebSearch {
    /// A search that uses `browser` for the search page and its vault for the key.
    pub fn new(browser: Browser) -> Self {
        Self { browser }
    }

    async fn exa_key(&self, ctx: &ToolContext) -> Option<String> {
        let vault = self.browser.vault()?;
        let using = Use {
            bot_id: ctx.bot_id,
            purpose: "web_search",
            approved_by: "gate",
        };
        let got = vault
            .resolve_command(&ctx.db, "", &[EXA_KEY_NAME.to_owned()], using)
            .await
            .ok()?;
        got.env
            .iter()
            .map(|(_, v)| v.trim().to_owned())
            .find(|v| !v.is_empty())
    }

    async fn exa(&self, base: &str, key: &str, query: &str, n: u64) -> Result<Vec<Hit>, String> {
        let client = reqwest::Client::builder()
            .timeout(EXA_TIME)
            .build()
            .map_err(|e| e.to_string())?;
        let body = json!({
            "query": query,
            "numResults": n,
            "contents": { "text": { "maxCharacters": SNIPPET_CHARS } }
        });
        let resp = client
            .post(format!("{}/search", base.trim_end_matches('/')))
            .header("x-api-key", key)
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        let text = resp.text().await.map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(parse_exa(&v))
    }

    async fn in_browser(
        &self,
        page_base: &str,
        query: &str,
        n: u64,
        ctx: &ToolContext,
    ) -> Result<Vec<Hit>, String> {
        let url = url::Url::parse_with_params(
            &format!("{}/html/", page_base.trim_end_matches('/')),
            [("q", query)],
        )
        .map_err(|e| e.to_string())?;
        let profile = self
            .browser
            .profile_for(ctx, None)
            .await
            .map_err(|e| crate::tool::model_text(&e))?;
        let page = self
            .browser
            .new_page(ctx, &profile)
            .await
            .map_err(|e| crate::tool::model_text(&e))?;
        let got = async {
            page.navigate(url.as_str(), PAGE_WAIT)
                .await
                .map_err(|e| crate::tool::model_text(&e))?;
            page.settle(Duration::from_secs(3)).await;
            page.evaluate(RESULTS_JS)
                .await
                .map_err(|e| crate::tool::model_text(&e))
        }
        .await;
        self.browser.close_page(ctx, &page).await;
        let mut hits = parse_page(&got?);
        hits.truncate(usize::try_from(n).unwrap_or(8));
        Ok(hits)
    }

    async fn run_search(&self, args: &Value, ctx: &ToolContext) -> ToolOutput {
        let Some(query) = crate::act::arg(args, "query") else {
            return ToolOutput::error(words::need("query"));
        };
        let n = crate::act::int(args, "count")
            .unwrap_or(DEFAULT_COUNT)
            .clamp(1, MAX_COUNT);
        let ends = self.browser.search_endpoints();
        let mut note = String::new();
        let key = self.exa_key(ctx).await;
        // with no key, an empty or failed page search tells the person where to set one
        let ask = if key.is_none() {
            words::ask_for_key()
        } else {
            String::new()
        };
        if let Some(key) = key {
            match self.exa(&ends.exa, &key, query, n).await {
                Ok(hits) => return ToolOutput::ok(words::search_result(query, "Exa", &hits)),
                Err(why) => note = words::search_exa_failed(&why),
            }
        }
        match self.in_browser(&ends.page, query, n, ctx).await {
            Ok(hits) => {
                let tail = if hits.is_empty() { ask.as_str() } else { "" };
                ToolOutput::ok(format!(
                    "{note}{}{tail}",
                    words::search_result(query, words::SEARCH_BROWSER, &hits)
                ))
            }
            Err(why) => ToolOutput::error(format!("{note}{}{ask}", words::search_failed(&why))),
        }
    }
}

/// Reads the results of the search page; the page answers with a list of objects.
const RESULTS_JS: &str = r#"Array.from(document.querySelectorAll('.result')).map(r => {
  const a = r.querySelector('a.result__a');
  const s = r.querySelector('.result__snippet');
  return a ? { title: a.textContent.trim(), href: a.getAttribute('href') || '', snippet: s ? s.textContent.trim() : '' } : null;
}).filter(Boolean)"#;

/// The real address behind a search page's link (those go through a redirect that carries it in `uddg`).
fn real_url(href: &str) -> Option<String> {
    let full = if href.starts_with("//") {
        format!("https:{href}")
    } else {
        href.to_owned()
    };
    let u = url::Url::parse(&full).ok()?;
    let target = u
        .query_pairs()
        .find(|(k, _)| k == "uddg")
        .map(|(_, v)| v.into_owned());
    let out = match target {
        Some(t) => url::Url::parse(&t).ok()?,
        None => u,
    };
    matches!(out.scheme(), "http" | "https").then(|| out.to_string())
}

fn parse_page(v: &Value) -> Vec<Hit> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").trim();
            Some(Hit {
                title: s("title").to_owned(),
                url: real_url(s("href"))?,
                date: String::new(),
                snippet: s("snippet").to_owned(),
            })
        })
        .collect()
}

fn parse_exa(v: &Value) -> Vec<Hit> {
    v.get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let url = s("url");
            (!url.is_empty()).then(|| Hit {
                title: s("title").to_owned(),
                url: url.to_owned(),
                date: s("publishedDate").chars().take(10).collect(),
                snippet: s("text").chars().take(SNIPPET_CHARS).collect(),
            })
        })
        .collect()
}

impl Tool for WebSearch {
    fn name(&self) -> &str {
        "web_search"
    }
    fn description(&self) -> &str {
        words::SEARCH_DESC
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": words::SEARCH_ARG_QUERY },
                "count": { "type": "integer", "description": words::SEARCH_ARG_COUNT }
            },
            "required": ["query"]
        })
    }
    fn category(&self) -> Option<&str> {
        Some("browser")
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { self.run_search(&args, &ctx).await })
    }
}

#[cfg(test)]
mod tests;
