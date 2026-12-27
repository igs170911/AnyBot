//! Shared state of the HTTP handlers.

mod agent;

use std::sync::{Arc, Mutex};

use std::future::Future;

use agent::{embedder, make_agent};
use anybot_agent::Agent;
use anybot_browser::Browser;
use anybot_files::{Files, Keeper};
use anybot_flows::Flows;
use anybot_gate::PermissionGate;
use anybot_machine::{Hub, Timing};
use anybot_memory::curate::Curation;
use anybot_memory::semantic::Semantic;
use anybot_provider::{AcpPool, Backoff};
use anybot_sandbox::Engine;
use anybot_screen::Screen;
use anybot_store::{Db, Vault};
use tokio::sync::{broadcast, watch};

use crate::api::ScanConfig;
use crate::auth::Lockouts;
use crate::logs::Logs;
use crate::push::{Presence, Pusher};
use crate::screen_hold::ScreenHold;
use crate::tls::Tls;

/// How this machine sandboxes commands (FR-gate-17). In this crate's own tests
/// the running program is the test runner, which cannot be the launcher, so
/// commands there run unwrapped and the gate is told the sandbox exists.
fn detect_engine() -> Engine {
    if cfg!(test) {
        return Engine::None;
    }
    Engine::detect("/proc/self/exe".into())
}

/// Cheap to clone; every handler gets one.
#[derive(Debug, Clone)]
pub struct AppState {
    pub(crate) db: Db,
    vault: Vault,
    lockout: Arc<Mutex<Lockouts>>,
    /// Wrong webhook passwords, apart from the logins (FR-wf-4).
    hook_lockout: Arc<Mutex<Lockouts>>,
    shutdown: watch::Sender<bool>,
    revoked: broadcast::Sender<String>,
    backoff: Backoff,
    agent: Agent,
    files: Files,
    keeper: Keeper,
    curation: Curation,
    flows: Flows,
    gate: PermissionGate,
    engine: Engine,
    browser: Browser,
    screen: Screen,
    hold: ScreenHold,
    shows: crate::shows::Shows,
    video: crate::video::Video,
    meaning: Arc<Semantic>,
    /// The built-in embedding model, kept so a switch back to it need not load it again.
    builtin_embed: Arc<dyn anybot_tools::Embedder>,
    acp: AcpPool,
    scan: ScanConfig,
    tls: Tls,
    presence: Presence,
    pusher: Pusher,
    logs: Logs,
    skill_remote: anybot_skills::Remote,
    hub: Hub,
    run: crate::runtime::Run,
    manage: crate::manage::ManageTool,
    mcp: anybot_mcp::Mcp,
}

/// AnyBot's own browser on this computer.
fn host_browser(db: &Db, gate: &PermissionGate, vault: &Vault) -> Browser {
    // with a person's desktop here, web pages are done in their own browser on it (12-12); the end-to-end build's
    // fake screen and these tests keep AnyBot's
    let desktop = crate::hand::has_screen() && !cfg!(any(test, feature = "fake-screen"));
    let browser = Browser::new(db.clone(), Arc::new(gate.clone()))
        .with_pictures()
        .with_vault(vault.clone())
        .on_a_desktop(desktop);
    // a browser ends with AnyBot, even when AnyBot is killed (NFR-files-5)
    match (cfg!(test), std::env::current_exe()) {
        (false, Ok(me)) => browser.with_watchdog(me),
        _ => browser,
    }
}

impl AppState {
    /// State on top of an opened database and the vault for its secrets.
    pub fn new(db: Db, vault: Vault) -> Self {
        let logs = Logs::new(
            db.path()
                .parent()
                .map_or_else(|| ".".into(), std::path::Path::to_path_buf)
                .join("logs"),
        );
        let backoff = Backoff::default();
        let acp = AcpPool::default();
        let home = std::env::home_dir().unwrap_or_else(|| "/".into());
        let engine = detect_engine();
        let available = engine.available() || cfg!(test);
        let gate = PermissionGate::new(db.clone(), home)
            .with_sandbox_support(available)
            .with_box_support(engine.boxes());
        let browser = host_browser(&db, &gate, &vault);
        let hub = Hub::new(db.clone(), gate.permit_check(), Timing::default())
            .with_gate(Arc::new(gate.clone()))
            .with_closed(Arc::new(gate.clone()))
            .with_fills(Arc::new(anybot_tools::VaultFills(vault.clone())));
        hub.set_update_source(Arc::new(crate::update::HandSource { db: db.clone() }));
        let data_dir = db
            .path()
            .parent()
            .map_or_else(|| ".".into(), std::path::Path::to_path_buf);
        let screen = Screen::new(
            crate::screen_here::backend_in(&data_dir),
            Arc::new(gate.clone()),
        )
        .with_fills(Arc::new(anybot_tools::VaultFills(vault.clone())));
        let screen = crate::screen_here::with_desks(screen, &data_dir);
        let hold = ScreenHold::default();
        let video = crate::video::Video::new(&data_dir);
        let builtin_embed = embedder(&data_dir);
        let meaning = Semantic::new(db.clone(), builtin_embed.clone());
        let manage = crate::manage::ManageTool::default();
        let mcp = agent::mcp_of(&vault, &gate);
        let (agent, files, curation, flows, keeper) = make_agent(
            &db,
            &vault,
            backoff,
            &acp,
            &gate,
            &engine,
            (&browser, &hub, &screen, &hold, &meaning, &manage, &mcp),
        );
        Self {
            agent,
            files,
            keeper,
            curation,
            flows,
            engine,
            gate,
            browser,
            screen,
            hold,
            shows: crate::shows::Shows::default(),
            video,
            meaning,
            builtin_embed,
            acp,
            db,
            vault,
            lockout: Arc::new(Mutex::new(Lockouts::default())),
            hook_lockout: Arc::new(Mutex::new(Lockouts::default())),
            shutdown: watch::channel(false).0,
            revoked: broadcast::channel(64).0,
            backoff,
            scan: ScanConfig::default(),
            tls: Tls::default(),
            presence: Presence::default(),
            pusher: Pusher::default(),
            logs,
            skill_remote: anybot_skills::Remote::default(),
            hub,
            run: crate::runtime::Run::default(),
            manage,
            mcp,
        }
    }

    /// Build the agent, files, curation and flows again from the current parts.
    fn rebuild_agent(&mut self) {
        (
            self.agent,
            self.files,
            self.curation,
            self.flows,
            self.keeper,
        ) = make_agent(
            &self.db,
            &self.vault,
            self.backoff,
            &self.acp,
            &self.gate,
            &self.engine,
            (
                &self.browser,
                &self.hub,
                &self.screen,
                &self.hold,
                &self.meaning,
                &self.manage,
                &self.mcp,
            ),
        );
    }

    /// Use other waits between retries of model calls (tests use none).
    #[must_use]
    pub fn with_backoff(mut self, backoff: Backoff) -> Self {
        self.backoff = backoff;
        self.rebuild_agent();
        self
    }

    /// Search memory by meaning with `emb` (tests use a stand-in model).
    #[cfg(test)]
    #[must_use]
    pub fn with_embedder(mut self, emb: Arc<dyn anybot_tools::Embedder>) -> Self {
        self.builtin_embed = emb.clone();
        self.meaning = Semantic::new(self.db.clone(), emb);
        self.rebuild_agent();
        self
    }

    /// Use `screen` as it is, with the gate it was made with.
    #[cfg(test)]
    pub(crate) fn with_screen(mut self, screen: Screen) -> Self {
        self.screen = screen;
        self
    }

    /// Use another screen backend on this computer (tests use the fake screen).
    #[cfg(any(test, feature = "fake-screen"))]
    #[must_use]
    pub fn with_screen_backend(mut self, backend: Arc<dyn anybot_screen::Backend>) -> Self {
        self.screen = Screen::new(backend, Arc::new(self.gate.clone()))
            .with_fills(Arc::new(anybot_tools::VaultFills(self.vault.clone())));
        self.rebuild_agent();
        self
    }

    /// Scan other ports or only this machine for Ollama (tests never scan a network).
    #[must_use]
    pub fn with_scan(mut self, scan: ScanConfig) -> Self {
        self.scan = scan;
        self
    }

    /// Fetch skills from another GitHub (tests use a fake one on this machine).
    #[must_use]
    pub fn with_skill_remote(mut self, remote: anybot_skills::Remote) -> Self {
        self.skill_remote = remote;
        self
    }

    /// Where skills are fetched from.
    pub(crate) fn skill_remote(&self) -> &anybot_skills::Remote {
        &self.skill_remote
    }

    /// Issue certificates for `names` instead of this machine's (tests have no fixed network).
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_tls_names(mut self, names: Vec<String>) -> Self {
        self.tls = Tls::with_names(names);
        self
    }

    /// The hands that are connected.
    pub(crate) fn hub(&self) -> &Hub {
        &self.hub
    }

    /// The log files.
    pub(crate) fn logs(&self) -> &Logs {
        &self.logs
    }

    /// https: whether it is on and which certificate is served.
    pub(crate) fn tls(&self) -> &Tls {
        &self.tls
    }

    /// Which thread each device is looking at.
    pub(crate) fn presence(&self) -> &Presence {
        &self.presence
    }

    /// Sends Web Push messages.
    pub(crate) fn pusher(&self) -> &Pusher {
        &self.pusher
    }

    /// What the first-run Ollama scan looks at.
    pub(crate) fn scan_config(&self) -> ScanConfig {
        self.scan
    }

    /// Waiting rules for retrying model calls.
    pub(crate) fn backoff(&self) -> Backoff {
        self.backoff
    }

    /// The running external-agent programs.
    pub(crate) fn acp(&self) -> &AcpPool {
        &self.acp
    }

    /// How commands are sandboxed on this machine.
    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The permission gate: rules, approval cards, permits.
    pub(crate) fn gate(&self) -> &PermissionGate {
        &self.gate
    }

    /// The conversation engine.
    pub(crate) fn agent(&self) -> &Agent {
        &self.agent
    }

    /// Reads a public page the way a workflow that watches one does.
    pub(crate) fn watched_pages(&self) -> anybot_browser::WebFetch {
        anybot_browser::WebFetch::new(Arc::new(self.gate.clone()))
            .with_browser(self.browser.clone())
    }

    /// The memory's background tidying and daily journal.
    pub(crate) fn flows(&self) -> &Flows {
        &self.flows
    }

    pub(crate) fn curation(&self) -> &Curation {
        &self.curation
    }

    /// The file and command tools (their background commands).
    pub(crate) fn files(&self) -> &Files {
        &self.files
    }

    /// The kept projects of the conversations (what changed, and going back).
    pub(crate) fn keeper(&self) -> &Keeper {
        &self.keeper
    }

    /// The browsers (their profiles, and whether one is installed).
    pub(crate) fn browser(&self) -> &Browser {
        &self.browser
    }

    /// Who has the screen of each machine, and which ones the person drives.
    /// The live video of the screens being watched.
    pub(crate) fn video(&self) -> &crate::video::Video {
        &self.video
    }

    pub(crate) fn shows(&self) -> &crate::shows::Shows {
        &self.shows
    }

    /// Who has the screen of each machine.
    pub(crate) fn screen_hold(&self) -> &ScreenHold {
        &self.hold
    }

    /// The screen tool of this computer.
    pub(crate) fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The database.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// The memory's search by meaning (FR-mem-10, 14).
    pub fn meaning(&self) -> &Semantic {
        &self.meaning
    }

    /// The built-in embedding model.
    pub(crate) fn builtin_embedder(&self) -> Arc<dyn anybot_tools::Embedder> {
        self.builtin_embed.clone()
    }

    /// The same, to keep.
    pub(crate) fn meaning_arc(&self) -> Arc<Semantic> {
        self.meaning.clone()
    }

    /// Sealed secrets (service keys).
    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// The MCP servers the person connected.
    pub(crate) fn mcp(&self) -> &anybot_mcp::Mcp {
        &self.mcp
    }

    /// The tool a Bot changes AnyBot with.
    pub(crate) fn manage(&self) -> &crate::manage::ManageTool {
        &self.manage
    }

    /// The login lockout counter.
    pub(crate) fn lockout(&self) -> std::sync::MutexGuard<'_, Lockouts> {
        self.lockout
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The webhook lockout counter (a wrong webhook password never locks a login).
    pub(crate) fn hook_lockout(&self) -> std::sync::MutexGuard<'_, Lockouts> {
        self.hook_lockout
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Revoke a device; its open streams are told to close.
    pub(crate) async fn revoke_device(&self, id: &str) -> Result<bool, anybot_store::Error> {
        let found = self.db.revoke_device(id).await?;
        let _ = self.revoked.send(id.to_owned());
        Ok(found)
    }

    /// Ids of devices revoked from now on.
    pub(crate) fn revocations(&self) -> broadcast::Receiver<String> {
        self.revoked.subscribe()
    }

    /// Tell long-lived responses (SSE) to finish.
    pub(crate) fn begin_shutdown(&self) {
        // send_replace stores the value even when nobody listens yet, so a
        // later shutting_down() still sees it.
        self.shutdown.send_replace(true);
        let pool = self.acp.clone();
        let browser = self.browser.clone();
        tokio::spawn(async move { pool.close_all().await });
        tokio::spawn(async move { browser.shutdown_all().await });
    }

    /// Before the program starts itself again: the browsers and external agents
    /// of this run are really gone (a stop leaves that to their watchdogs, which
    /// a restart in place would not wake).
    pub async fn wind_down(&self) {
        self.acp.close_all().await;
        self.browser.shutdown_all().await;
    }

    /// This run: uptime, where it listens, restart (FR-set-18, 28).
    pub fn run(&self) -> &crate::runtime::Run {
        &self.run
    }

    /// Resolves when shutdown begins.
    pub(crate) fn shutting_down(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut rx = self.shutdown.subscribe();
        async move {
            // The sender lives as long as any state clone, so Err cannot happen.
            let _ = rx.wait_for(|v| *v).await;
        }
    }
}

#[cfg(test)]
mod tests;
