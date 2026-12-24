//! Signing in to an MCP server process that asks for it (the fake one of this crate with `--oauth`).

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use anybot_mcp::{Error, Mcp, Secrets, Target};
use anybot_store::{Db, McpRow, NewMcp, Vault};
use anybot_tools::BoxFuture;
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use serde_json::json;

struct Service(Child, String);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The service, whose tokens live `seconds`, and its address.
fn service(seconds: u64) -> Service {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fake_mcp_server"))
        .args(["--http", &format!("--oauth={seconds}")])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| unreachable!("start it: {e}"));
    let mut line = String::new();
    if let Some(out) = child.stdout.take() {
        let _ = BufReader::new(out).read_line(&mut line);
    }
    let port = line.trim().trim_start_matches("PORT=").to_owned();
    Service(child, format!("http://127.0.0.1:{port}"))
}

struct Kept(Vault);

impl Secrets for Kept {
    fn reveal<'a>(&'a self, db: &'a Db, id: i64) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { self.0.reveal_for_request(db, id).await.ok().flatten() })
    }

    fn keep<'a>(&'a self, db: &'a Db, id: i64, value: String) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            self.0
                .renew_mcp_sign_in(db, id, &value)
                .await
                .unwrap_or(false)
        })
    }
}

struct Rig {
    s: Setup,
    vault: Vault,
    mcp: Mcp,
    row: McpRow,
}

impl Rig {
    async fn new(name: &str, base: &str) -> Self {
        let s = setup(name, 1).await;
        let dir = anybot_store::scratch::dir("mcp-sign-in", name);
        let vault = Vault::new(Arc::new(anybot_store::FileSource::new(&dir)));
        let new = NewMcp {
            name: "web".into(),
            transport: "http".into(),
            command: String::new(),
            args: Vec::new(),
            env: json!({}),
            url: format!("{base}/mcp"),
            headers: json!({}),
            enabled: true,
        };
        let row = s.db.add_mcp_server(new).await;
        let row = row.unwrap_or_else(|e| unreachable!("add it: {e}"));
        let mcp = Mcp::new(Arc::new(Kept(vault.clone())), Arc::new(AcceptAll))
            .with_pause(Duration::from_millis(1));
        Self { s, vault, mcp, row }
    }

    /// Go to the service's page (which says yes at once), come back and keep the tokens.
    async fn sign_in(&mut self) -> Result<(), Error> {
        let target = Target {
            id: Some(self.row.id),
            name: String::new(),
            url: self.row.url.clone(),
        };
        let ins = self.mcp.sign_ins();
        let (page, key) = ins
            .begin(target.clone(), "http://localhost:7700/oauth/callback")
            .await?;
        assert_eq!(ins.server(&key), Some(None));
        let back = visit(&page).await;
        assert!(back.starts_with("http://localhost:7700/oauth/callback?code="));
        let (same, to, tokens) = ins.finish(&back).await?;
        assert_eq!((&same, &to), (&key, &target));
        let kept = self
            .vault
            .set_mcp_sign_in(&self.s.db, self.row.id, "t", &tokens)
            .await;
        assert_eq!(kept.ok(), Some(true));
        ins.landed(&key, self.row.id);
        assert_eq!(ins.server(&key), Some(Some(self.row.id)));
        // the same way back does not work twice
        assert_eq!(ins.finish(&back).await, Err(Error::SignInLost));
        let row = self.s.db.get_mcp_server(self.row.id).await;
        self.row = row
            .ok()
            .flatten()
            .unwrap_or_else(|| unreachable!("it is there"));
        Ok(())
    }

    async fn tools(&self) -> Result<usize, Error> {
        self.mcp.test(&self.s.db, &self.row).await.map(|t| t.len())
    }
}

/// Where the page sends the browser.
async fn visit(page: &str) -> String {
    let stay = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
    let answer = match stay.build() {
        Ok(c) => c.get(page).send().await,
        Err(e) => Err(e),
    };
    answer
        .ok()
        .and_then(|r| {
            r.headers()
                .get("location")?
                .to_str()
                .ok()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_server_that_asks_for_it_is_signed_in_to_and_then_works() {
    let web = service(3600);
    let mut r = Rig::new("sign-in-works", &web.1).await;
    assert_eq!(r.tools().await, Err(Error::SignIn));
    r.sign_in().await.unwrap();
    assert!(r.tools().await.unwrap() > 0);
    // taken back at the service: it says so, and signing in again works
    visit(&format!("{}/revoke", web.1)).await;
    assert_eq!(r.tools().await, Err(Error::SignIn));
    r.sign_in().await.unwrap();
    assert!(r.tools().await.unwrap() > 0);
}

// INV-mcp-3: a token that runs out is renewed, and what replaces it is kept (an old one works only once)
#[tokio::test]
async fn tokens_that_run_out_are_renewed_and_the_new_ones_kept() {
    let web = service(1);
    let mut r = Rig::new("sign-in-renews", &web.1).await;
    r.sign_in().await.unwrap();
    for _ in 0..2 {
        tokio::time::sleep(Duration::from_millis(1100)).await;
        // a fresh connection each time, as after AnyBot started again
        assert!(r.tools().await.unwrap() > 0);
    }
}

#[tokio::test]
async fn a_refusal_and_a_server_without_a_sign_in_say_so() {
    let web = service(3600);
    let r = Rig::new("sign-in-refused", &web.1).await;
    let target = Target {
        id: None,
        name: "web".into(),
        url: r.row.url.clone(),
    };
    let ins = r.mcp.sign_ins();
    let back = "http://localhost:7700/oauth/callback";
    let (_, key) = ins.begin(target.clone(), back).await.unwrap();
    let no = format!("{back}?error=access_denied&error_description=not+now&state={key}");
    assert_eq!(
        ins.finish(&no).await,
        Err(Error::SignInFailed("not now".into()))
    );
    let nothing = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = nothing.local_addr().unwrap().port();
    drop(nothing);
    let gone = Target {
        url: format!("http://127.0.0.1:{port}/mcp"),
        ..target
    };
    assert!(ins.begin(gone, back).await.is_err());
}
