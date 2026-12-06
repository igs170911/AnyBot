//! Shared state of the HTTP handlers.

use std::sync::{Arc, Mutex};

use std::future::Future;

use anybot_agent::Agent;
use anybot_browser::Browser;
use anybot_files::Files;
use anybot_flows::Flows;
use anybot_gate::PermissionGate;
use anybot_machine::{Hub, Timing};
use anybot_memory::Memory;
use anybot_memory::curate::Curation;
use anybot_memory::semantic::Semantic;
use anybot_provider::{AcpPool, Backoff};
use anybot_sandbox::{Engine, Jail};
use anybot_screen::Screen;
use anybot_store::{Db, Vault};
use anybot_tools::Toolbox;
use tokio::sync::{broadcast, watch};

use crate::api::ScanConfig;
use crate::auth::Lockouts;
use crate::gateway::SavedServices;
use crate::logs::Logs;
use crate::push::{Presence, Pusher};
use crate::screen_hold::{HeldComputer, HeldMachines, ScreenHold};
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

/// The model the memory searches by meaning with (FR-mem-10): the built-in
/// one, fetched on first use. This crate's tests have none (no download).
fn embedder(data_dir: &std::path::Path) -> Arc<dyn anybot_tools::Embedder> {
    if cfg!(test) {
        return Arc::new(anybot_tools::NoEmbedder);
    }
    Arc::new(anybot_embed::LocalEmbedder::new(data_dir))
}

fn make_agent(
    db: &Db,
    vault: &Vault,
    backoff: Backoff,
    acp: &AcpPool,
    gate: &PermissionGate,
    engine: &Engine,
    (browser, hub, screen, hold, meaning): (&Browser, &Hub, &Screen, &ScreenHold, &Arc<Semantic>),
) -> (Agent, Files, Curation, Flows) {
    let gateway = Arc::new(SavedServices::new(
        db.clone(),
        vault.clone(),
        backoff,
        acp.clone(),
    ));
    let jail = Arc::new(Jail::new(
        engine.clone(),
        Arc::new(gate.clone()),
        gate.home().to_path_buf(),
    ));
    let files = Files::new(vault.clone())
        .with_sandbox(jail.clone())
        .with_hide(jail)
        .with_permit_check(gate.permit_check());
    // in this crate's tests the running program is the test runner, not AnyBot
    let files = match std::env::current_exe() {
        Ok(me) if !cfg!(test) => files.with_watchdog(me),
        _ => files,
    };
    let memory = Memory::new(vault.clone())
        .with_permit_check(gate.permit_check())
        .with_meaning(meaning.clone());
    let questions = anybot_tools::Questions::default();
    // the engine is made after the agent (its cards are the agent's turns): handed over below
    let workflow = anybot_flows::WorkflowTool::default();
    let tools = Toolbox::default()
        .with_questions(questions.clone())
        .with_gate(Arc::new(gate.clone()))
        .with_vault(vault.clone())
        .with_tools(files.tools())
        .with_tools(memory.tools())
        .with_tools(browser.tools(&gate.permit_check()))
        .with_tools(
            screen
                .tools(&gate.permit_check())
                .into_iter()
                .map(|t| HeldComputer::wrap(t, hold)),
        )
        // a step only the person can do, with the card closing by itself when it is done (#562)
        .with_tools(screen.hand_over_tools(questions.clone(), &gate.permit_check()))
        .with_machines(Arc::new(HeldMachines::new(hub.clone(), hold, browser)))
        .with_tools([
            Arc::new(anybot_skills::UseSkill) as Arc<dyn anybot_tools::Tool>,
            Arc::new(anybot_skills::SaveSkill) as Arc<dyn anybot_tools::Tool>,
            Arc::new(anybot_machine::UseMachine::new(
                questions.clone(),
                hub.clone(),
            )),
            Arc::new(anybot_gate::ProposeRule) as Arc<dyn anybot_tools::Tool>,
            Arc::new(workflow.clone()) as Arc<dyn anybot_tools::Tool>,
        ]);
    // the memory tidies conversations in the background with the Bot's own model (FR-mem-26)
    let ask = Arc::new(anybot_agent::GatewayAsk::new(db.clone(), gateway.clone()));
    // the check before publishing reads with the Bot's own model, and asks through the same cards as `ask_user`
    let post_check = Arc::new(anybot_browser::ModelPostCheck::new(db.clone(), ask.clone()));
    browser.set_post_check(post_check.clone());
    hub.set_post_check(post_check);
    browser.set_questions(questions);
    // a finished job is looked back at and offered as a skill, with the same model (M4-29)
    let learner = anybot_skills::Learner::new(db.clone(), ask.clone());
    let curation = Curation::new(db.clone(), memory, ask.clone());
    let agent = Agent::with_toolbox(db.clone(), gateway, tools)
        .with_prompt_context(Arc::new(
            anybot_memory::context::MemoryContext::new(
                db.clone(),
                Arc::new(anybot_skills::SkillsContext::new(db.clone())),
            )
            .with_meaning(meaning.clone()),
        ))
        // one turn ends for the memory and for the screen it held
        .with_curator(Arc::new(anybot_tools::Curators::new(vec![
            Arc::new(curation.clone()),
            Arc::new(hold.clone()),
            Arc::new(learner),
        ])));
    // a workflow's cards are turns of this same agent (FR-wf-5)
    let hands = crate::flow_hands::AgentHands {
        db: db.clone(),
        agent: agent.clone(),
        ask,
    };
    let flows = Flows::new(db.clone(), Arc::new(hands));
    workflow.bind(flows.clone());
    (agent, files, curation, flows)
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
    curation: Curation,
    flows: Flows,
    gate: PermissionGate,
    engine: Engine,
    browser: Browser,
    screen: Screen,
    hold: ScreenHold,
    video: crate::video::Video,
    meaning: Arc<Semantic>,
    acp: AcpPool,
    scan: ScanConfig,
    tls: Tls,
    presence: Presence,
    pusher: Pusher,
    logs: Logs,
    skill_remote: anybot_skills::Remote,
    hub: Hub,
    run: crate::runtime::Run,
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
        let gate = PermissionGate::new(db.clone(), home).with_sandbox_support(available);
        let mut browser =
            Browser::new(db.clone(), Arc::new(gate.clone())).with_vault(vault.clone());
        // a browser ends with AnyBot, even when AnyBot is killed (NFR-files-5)
        if let (false, Ok(me)) = (cfg!(test), std::env::current_exe()) {
            browser = browser.with_watchdog(me);
        }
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
        );
        let hold = ScreenHold::default();
        let video = crate::video::Video::new(&data_dir);
        let meaning = Semantic::new(db.clone(), embedder(&data_dir));
        let (agent, files, curation, flows) = make_agent(
            &db,
            &vault,
            backoff,
            &acp,
            &gate,
            &engine,
            (&browser, &hub, &screen, &hold, &meaning),
        );
        Self {
            agent,
            files,
            curation,
            flows,
            engine,
            gate,
            browser,
            screen,
            hold,
            video,
            meaning,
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
        }
    }

    /// Use other waits between retries of model calls (tests use none).
    #[must_use]
    pub fn with_backoff(mut self, backoff: Backoff) -> Self {
        self.backoff = backoff;
        (self.agent, self.files, self.curation, self.flows) = make_agent(
            &self.db,
            &self.vault,
            backoff,
            &self.acp,
            &self.gate,
            &self.engine,
            (
                &self.browser,
                &self.hub,
                &self.screen,
                &self.hold,
                &self.meaning,
            ),
        );
        self
    }

    /// Use another screen backend on this computer (tests use the fake screen).
    #[cfg(any(test, feature = "fake-screen"))]
    #[must_use]
    pub fn with_screen_backend(mut self, backend: Arc<dyn anybot_screen::Backend>) -> Self {
        self.screen = Screen::new(backend, Arc::new(self.gate.clone()));
        (self.agent, self.files, self.curation, self.flows) = make_agent(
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
            ),
        );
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

    /// The browsers (their profiles, and whether one is installed).
    pub(crate) fn browser(&self) -> &Browser {
        &self.browser
    }

    /// Who has the screen of each machine, and which ones the person drives.
    /// The live video of the screens being watched.
    pub(crate) fn video(&self) -> &crate::video::Video {
        &self.video
    }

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

    /// The same, to keep.
    pub(crate) fn meaning_arc(&self) -> Arc<Semantic> {
        self.meaning.clone()
    }

    /// Sealed secrets (service keys).
    pub fn vault(&self) -> &Vault {
        &self.vault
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
