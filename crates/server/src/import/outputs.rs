//! What becomes a file in 產出檔案: pages as Markdown, the connectors (also added to the MCP servers), the JSON exports and the report.

use anybot_core::Zone;
use anybot_core::render;
use anybot_legacy::{Old, OldPage};
use anybot_store::{Kind, NewFile, NewSecret};
use serde_json::{Value, json};

use super::make::Job;

/// A time on the clock of the time zone in use (FR-set-14).
fn when(zone: &Zone, ms: i64) -> String {
    zone.minute(ms)
}

/// A file name without path separators or control characters.
fn file_name(name: &str, ext: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    let clean = if clean.is_empty() {
        "page".to_owned()
    } else {
        clean
    };
    format!("{clean}.{ext}")
}

impl Job<'_> {
    /// The Bot a file is listed under: the page's author when it came along, else the first imported Bot.
    async fn owner(&self, author: Option<u64>) -> Option<i64> {
        if let Some(id) = author.and_then(|a| self.bots.get(&a)) {
            return Some(*id);
        }
        if let Some(id) = self.bots.values().min() {
            return Some(*id);
        }
        let live = self.db().list_bots(false).await.ok()?;
        live.iter().find(|b| b.kind == "bot").map(|b| b.id)
    }

    /// Write `text` as a file of `bot` named `name`; returns its id.
    async fn put(&mut self, bot: i64, name: &str, text: &str) -> Result<String, String> {
        let dir = self.db().data_dir().join(super::WORK_DIR);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("out-{}-{}", self.batch, self.report.files.len()));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        let f = NewFile {
            name: name.to_owned(),
            bot_id: bot,
            thread_id: None,
            machine: "host".into(),
        };
        let row = self
            .db()
            .import_file(tmp, f, true)
            .await
            .map_err(|e| e.to_string())?;
        self.report.files.push((row.id.clone(), name.to_owned()));
        Ok(row.id)
    }

    fn page_md(&self, p: &OldPage, orphan: bool, zone: &Zone) -> String {
        let t = |k: &str, a: &[(&str, &str)]| render(self.lang, &format!("import.{k}"), a);
        let mut md = format!("# {}\n\n", p.title);
        let line = t(
            "page_times",
            &[
                ("created", &when(zone, p.created_ms)),
                ("updated", &when(zone, p.updated_ms)),
            ],
        );
        md.push_str(&format!("_{line}_\n\n"));
        if orphan {
            md.push_str(&format!("_{}_\n\n", t("page_unknown_bot", &[])));
        }
        md.push_str(&p.body);
        if !p.history.is_empty() {
            md.push_str(&format!("\n\n---\n\n## {}\n", t("page_history", &[])));
            for (rev, at, body) in &p.history {
                let head = t(
                    "page_version",
                    &[("n", &rev.to_string()), ("when", &when(zone, *at))],
                );
                md.push_str(&format!("\n### {head}\n\n{body}\n"));
            }
        }
        md
    }

    pub(super) async fn outputs(&mut self, old: &Old) -> Result<(), String> {
        self.step("files");
        let zone = anybot_tools::zone(self.db()).await;
        for p in &old.pages {
            self.tick();
            let key = p.id.to_string();
            if self.found("page", &key).await?.is_some() {
                self.report.again("pages");
                continue;
            }
            let author = self.bots.get(&p.bot).copied();
            let Some(bot) = self.owner(Some(p.bot)).await else {
                continue;
            };
            let md = self.page_md(p, author.is_none(), &zone);
            let id = self.put(bot, &file_name(&p.title, "md"), &md).await?;
            self.record("page", &key, id).await?;
            self.report.add("pages", 1);
        }
        self.mcp(old).await?;
        for o in &old.other {
            self.tick();
            let key = format!("other:{}", o.kind);
            if self.found("file", &key).await?.is_some() {
                continue;
            }
            let Some(bot) = self.owner(None).await else {
                continue;
            };
            let text = serde_json::to_string_pretty(&o.data).unwrap_or_default();
            let id = self
                .put(bot, &format!("old-{}.json", o.kind), &text)
                .await?;
            self.record("file", &key, id).await?;
            self.report.add("other", o.count);
        }
        self.report_file(old).await
    }

    /// The connectors as one file to restore later; their secret values sealed as service keys.
    async fn mcp(&mut self, old: &Old) -> Result<(), String> {
        if old.mcp.is_empty() || self.found("file", "mcp").await?.is_some() {
            return Ok(());
        }
        self.tick();
        let Some(bot) = self.owner(None).await else {
            return Ok(());
        };
        let mut list: Vec<Value> = Vec::new();
        for m in &old.mcp {
            let mut config = m.config.clone();
            let mut ids = std::collections::HashMap::new();
            for (path, value) in &m.secrets {
                let name = format!("MCP {} {path}", m.name);
                let new = NewSecret {
                    kind: Kind::ServiceKey,
                    name: name.clone(),
                    env_name: None,
                    hint: String::new(),
                    bots: Vec::new(),
                    value: value.expose().to_owned(),
                };
                let id = self
                    .state
                    .vault()
                    .add_secret(self.db(), new)
                    .await
                    .map_err(|e| e.to_string())?;
                self.record("secret", &format!("mcp:{}:{path}", m.name), id)
                    .await?;
                ids.insert(path.clone(), id);
                let slot = match path.split_once('.') {
                    Some((a, b)) => config.get_mut(a).and_then(|x| x.get_mut(b)),
                    None => config.get_mut(path.as_str()),
                };
                if let Some(v) = slot {
                    *v = json!({ "secret": name });
                }
            }
            self.mcp_row(m, &ids).await?;
            list.push(config);
        }
        let text =
            serde_json::to_string_pretty(&json!({ "mcp_servers": list })).unwrap_or_default();
        let id = self.put(bot, "mcp-servers.json", &text).await?;
        self.record("file", "mcp", id).await?;
        self.report.add("mcp", old.mcp.len());
        Ok(())
    }

    /// The report, kept as a file too (FR-mig-8).
    async fn report_file(&mut self, old: &Old) -> Result<(), String> {
        let Some(bot) = self.owner(None).await else {
            return Ok(());
        };
        let md = self
            .report
            .markdown(self.lang, &old.folder.display().to_string());
        let id = self.put(bot, "import-report.md", &md).await?;
        self.record("file", &format!("report:{}", self.batch), id)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_have_no_paths() {
        assert_eq!(file_name("a/b\\c", "md"), "a-b-c.md");
        assert_eq!(file_name("  ", "md"), "page.md");
        assert_eq!(file_name(&"x".repeat(200), "json").chars().count(), 85);
    }

    #[test]
    fn times_are_written_as_dates() {
        assert_eq!(when(&Zone::UTC, 1_762_300_000_000).len(), 16);
    }
}
