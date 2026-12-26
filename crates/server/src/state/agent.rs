//! Making the agent and what it runs with: the tools, the memory (with its search by meaning), the background curators and the workflows.

use std::sync::Arc;

use anybot_agent::Agent;
use anybot_browser::Browser;
use anybot_files::{Files, Keeper};
use anybot_flows::Flows;
use anybot_gate::PermissionGate;
use anybot_machine::Hub;
use anybot_memory::Memory;
use anybot_memory::curate::Curation;
use anybot_memory::semantic::Semantic;
use anybot_provider::{AcpPool, Backoff};
use anybot_sandbox::{Engine, Jail};
use anybot_screen::Screen;
use anybot_store::{Db, Vault};
use anybot_tools::Toolbox;

use crate::gateway::SavedServices;
use crate::manage::ManageTool;
use crate::screen_hold::{HeldComputer, HeldMachines, ScreenHold};

/// The file and command tools, and the jail they keep to (what the gate closes to a Bot is hidden from it).
fn files_and_jail(engine: &Engine, gate: &PermissionGate, vault: &Vault) -> (Files, Arc<Jail>) {
    let jail = Arc::new(Jail::new(
        engine.clone(),
        Arc::new(gate.clone()),
        gate.home().to_path_buf(),
    ));
    let files = Files::new(vault.clone())
        .with_sandbox(jail.clone())
        .with_hide(jail.clone())
        .with_permit_check(gate.permit_check());
    // in this crate's tests the running program is the test runner, not AnyBot
    let files = match std::env::current_exe() {
        Ok(me) if !cfg!(test) => files.with_watchdog(me),
        _ => files,
    };
    (files, jail)
}

/// The model the memory searches by meaning with (FR-mem-10): the built-in
/// one, fetched on first use. This crate's tests have none (no download).
pub(super) fn embedder(data_dir: &std::path::Path) -> Arc<dyn anybot_tools::Embedder> {
    if cfg!(test) {
        return Arc::new(anybot_tools::NoEmbedder);
    }
    Arc::new(anybot_embed::LocalEmbedder::new(data_dir))
}

/// The MCP servers the person connected: their secrets come from the vault and every tool runs behind the gate's permit check.
pub(super) fn mcp_of(vault: &Vault, gate: &PermissionGate) -> anybot_mcp::Mcp {
    anybot_mcp::Mcp::new(
        Arc::new(crate::mcp_vault::VaultSecrets::new(vault.clone())),
        gate.permit_check(),
    )
}

/// The screen tools, each holding the screen while it works, and the step only the person can do: on
/// the Bot's own tab or a screen, with the card opening that picture and closing by itself when it is
/// done (#562, #670).
fn screen_tools(
    screen: &Screen,
    browser: &Browser,
    hold: &ScreenHold,
    questions: &anybot_tools::Questions,
    gate: &PermissionGate,
) -> Vec<Arc<dyn anybot_tools::Tool>> {
    let check = gate.permit_check();
    let mut tools: Vec<_> = screen
        .tools(&check)
        .into_iter()
        .map(|t| HeldComputer::wrap(t, hold, screen, &check))
        .collect();
    tools.extend(screen.hand_over_tools(questions.clone(), Arc::new(browser.clone()), &check));
    tools
}

pub(super) fn make_agent(
    db: &Db,
    vault: &Vault,
    backoff: Backoff,
    acp: &AcpPool,
    gate: &PermissionGate,
    engine: &Engine,
    (browser, hub, screen, hold, meaning, manage, mcp): (
        &Browser,
        &Hub,
        &Screen,
        &ScreenHold,
        &Arc<Semantic>,
        &ManageTool,
        &anybot_mcp::Mcp,
    ),
) -> (Agent, Files, Curation, Flows, Keeper) {
    let gateway = Arc::new(SavedServices::new(
        db.clone(),
        vault.clone(),
        backoff,
        acp.clone(),
    ));
    let (files, jail) = files_and_jail(engine, gate, vault);
    let memory = Memory::new(vault.clone())
        .with_permit_check(gate.permit_check())
        .with_meaning(meaning.clone());
    let questions = anybot_tools::Questions::default();
    // the engine is made after the agent (its cards are the agent's turns): handed over below
    let workflow = anybot_flows::WorkflowTool::default();
    let keeper = Keeper::new(db.clone());
    let tools = Toolbox::default()
        .with_questions(questions.clone())
        .with_gate(Arc::new(gate.clone()))
        .with_vault(vault.clone())
        .with_tools(files.tools())
        .with_tools(memory.tools())
        .with_tools(browser.tools(&gate.permit_check()))
        .with_tools(screen_tools(screen, browser, hold, &questions, gate))
        .with_machines(Arc::new(HeldMachines::new(hub.clone(), hold, browser)))
        .with_source(Arc::new(mcp.clone()))
        .with_copies(Arc::new(crate::copies::ProjectCopies::default()))
        .with_review(keeper.review_tools(jail))
        .with_tools([
            Arc::new(anybot_skills::UseSkill) as Arc<dyn anybot_tools::Tool>,
            Arc::new(anybot_skills::SaveSkill) as Arc<dyn anybot_tools::Tool>,
            Arc::new(anybot_machine::UseMachine::new(
                questions.clone(),
                hub.clone(),
            )),
            Arc::new(anybot_gate::ProposeRule) as Arc<dyn anybot_tools::Tool>,
            Arc::new(workflow.clone()) as Arc<dyn anybot_tools::Tool>,
            Arc::new(manage.clone()) as Arc<dyn anybot_tools::Tool>,
            Arc::new(crate::page_tool::PageTool) as Arc<dyn anybot_tools::Tool>,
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
            // the project a conversation works in is kept before and after every turn
            Arc::new(keeper.clone()),
        ])));
    agent.watch_jobs();
    // a workflow's cards are turns of this same agent (FR-wf-5)
    let hands = crate::flow_hands::AgentHands {
        db: db.clone(),
        agent: agent.clone(),
        ask,
        pages: anybot_browser::WebFetch::new(Arc::new(gate.clone())).with_browser(browser.clone()),
    };
    let flows = Flows::new(db.clone(), Arc::new(hands));
    workflow.bind(flows.clone());
    workflow.guard(Arc::new(gate.clone()));
    (agent, files, curation, flows, keeper)
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mem-10: this crate's tests never download the model
    #[test]
    fn tests_search_by_words_only() {
        let e = embedder(std::path::Path::new("unused"));
        assert_eq!(e.state(), anybot_tools::EmbedState::Missing);
        assert!(e.model().is_empty());
    }
}
