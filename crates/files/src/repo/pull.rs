//! Pull requests on GitHub: push the branch, open one with the person's `gh`, and read how its checks go.

use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;

use super::clone::Source;
use super::run::{Trouble, run};
use super::{Repo, RepoError};

/// Where `gh` is when the service AnyBot runs as does not find it by name.
const GH: [&str; 3] = ["gh", "/opt/homebrew/bin/gh", "/usr/local/bin/gh"];

/// How many checks ended well, badly, or not yet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Checks {
    pub passed: usize,
    pub failed: usize,
    pub pending: usize,
}

/// The pull request of a branch, or the page where one can be opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pull {
    pub url: String,
    /// `None`: there is none yet, `url` is where to open it.
    pub number: Option<u64>,
    /// `open`, `merged` or `closed`; empty when there is none.
    pub state: String,
    pub checks: Checks,
    /// Why `gh` could not do it, when it could not.
    pub why: String,
}

/// Count the checks in what `gh pr view` said.
fn checks(v: &Value) -> Checks {
    let mut n = Checks::default();
    for c in v["statusCheckRollup"].as_array().into_iter().flatten() {
        // a check run has a conclusion once it is over; a plain status has only a state
        let ended = c["conclusion"].as_str().filter(|s| !s.is_empty());
        match ended.or(c["state"].as_str()).unwrap_or_default() {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => n.passed += 1,
            "" | "PENDING" | "EXPECTED" => n.pending += 1,
            _ => n.failed += 1,
        }
    }
    n
}

impl Repo {
    /// `owner/name` of `origin` on GitHub.
    pub(super) async fn github(&self) -> Option<String> {
        let url = self.one(&["config", "--get", "remote.origin.url"]).await?;
        Source::read(&url).map(|s| s.slug)
    }

    /// What the branch is called on GitHub: its own name, or `spare` when it is the one pull
    /// requests go into (work done right on `main` is not pushed to `main`).
    async fn branch_there(&self, spare: &str) -> String {
        let base = self.base().await;
        let here = self.branch().await;
        here.filter(|b| Some(b) != base.as_ref())
            .unwrap_or_else(|| spare.to_owned())
    }

    async fn gh(&self, tools: &[&str], args: &[&str]) -> Result<String, Trouble> {
        for name in tools {
            let mut c = Command::new(name);
            c.args(args);
            match run(c, &self.root).await {
                Err(Trouble::Missing) => {}
                other => return other,
            }
        }
        Err(Trouble::Missing)
    }

    /// The pull request of this branch; `None` when the branch was never pushed.
    pub async fn pull(&self, spare: &str) -> Result<Option<Pull>, RepoError> {
        self.pull_with(&GH, spare).await
    }

    pub(super) async fn pull_with(
        &self,
        tools: &[&str],
        spare: &str,
    ) -> Result<Option<Pull>, RepoError> {
        let slug = self.github().await.ok_or(RepoError::NoGitHub)?;
        let branch = self.branch_there(spare).await;
        if !self.on_origin(&branch).await {
            return Ok(None);
        }
        let fields = "number,url,state,statusCheckRollup";
        let args = ["pr", "view", &branch, "-R", &slug, "--json", fields];
        let (said, why) = match self.gh(tools, &args).await {
            Ok(out) => (serde_json::from_str::<Value>(&out).ok(), String::new()),
            Err(Trouble::Missing) => (None, String::new()),
            Err(Trouble::Said(s)) if s.contains("no pull requests found") => (None, String::new()),
            Err(Trouble::Said(s)) => (None, s),
        };
        if let Some(v) = said {
            return Ok(Some(Pull {
                url: v["url"].as_str().unwrap_or_default().to_owned(),
                number: v["number"].as_u64(),
                state: v["state"].as_str().unwrap_or_default().to_lowercase(),
                checks: checks(&v),
                why,
            }));
        }
        let base = self.base().await.unwrap_or_else(|| "main".into());
        Ok(Some(Pull {
            url: format!("https://github.com/{slug}/compare/{base}...{branch}?expand=1"),
            number: None,
            state: String::new(),
            checks: Checks::default(),
            why,
        }))
    }

    /// Push the commits, and open a pull request unless the branch has an open one. Never by force.
    /// Without `gh` the branch is pushed all the same, and the answer says where to open one.
    pub async fn propose(&self, spare: &str, title: &str, body: &str) -> Result<Pull, RepoError> {
        self.propose_with(&GH, spare, title, body).await
    }

    pub(super) async fn propose_with(
        &self,
        tools: &[&str],
        spare: &str,
        title: &str,
        body: &str,
    ) -> Result<Pull, RepoError> {
        let slug = self.github().await.ok_or(RepoError::NoGitHub)?;
        let s = self.state().await?;
        if s.base.is_some() && s.commits.is_empty() {
            return Err(RepoError::Nothing);
        }
        let branch = self.branch_there(spare).await;
        let to = format!("HEAD:refs/heads/{branch}");
        self.git(&["push", "--quiet", "origin", &to], &[]).await?;
        let there = self.pull_with(tools, spare).await?;
        if let Some(p) = there.filter(|p| p.state == "open") {
            return Ok(p);
        }
        let base = self.base().await.unwrap_or_else(|| "main".into());
        let args = [
            "pr", "create", "-R", &slug, "--head", &branch, "--base", &base, "--title", title,
            "--body", body,
        ];
        let made = self.gh(tools, &args).await;
        let mut now = self
            .pull_with(tools, spare)
            .await?
            .ok_or(RepoError::Nothing)?;
        if let (Err(Trouble::Said(why)), None) = (made, now.number) {
            now.why = why;
        }
        Ok(now)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;

    #[test]
    fn checks_are_counted_whether_they_are_runs_or_plain_statuses() {
        let v = json!({ "statusCheckRollup": [
            { "status": "COMPLETED", "conclusion": "SUCCESS" },
            { "status": "COMPLETED", "conclusion": "SKIPPED" },
            { "status": "COMPLETED", "conclusion": "TIMED_OUT" },
            { "status": "IN_PROGRESS", "conclusion": "" },
            { "state": "SUCCESS" },
            { "state": "FAILURE" },
            { "state": "PENDING" },
        ]});
        let want = Checks {
            passed: 3,
            failed: 2,
            pending: 2,
        };
        assert_eq!(checks(&v), want);
        assert_eq!(checks(&json!({})), Checks::default());
    }

    #[test]
    fn there_is_a_name_to_try_for_a_service_without_a_path() {
        assert!(GH.iter().skip(1).all(|p| Path::new(p).starts_with("/")));
    }
}
