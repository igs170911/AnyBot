//! Tests of the toolbox: registering, finding, offering by switch and gate, and hiding secrets.

use std::sync::Arc;

use anybot_store::{FileSource, Kind, NewSecret, Vault};
use serde_json::{Value, json};

use super::Toolbox;
use crate::test_support::{AllowAll, setup};
use crate::{BoxFuture, Tool, ToolContext, ToolOutput, Verdict};

struct Named(&'static str, &'static str);

impl Tool for Named {
    fn name(&self) -> &str {
        self.0
    }
    fn description(&self) -> &str {
        self.1
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok(self.1) })
    }
}

fn names(b: &Toolbox) -> Vec<String> {
    let mut v: Vec<String> = b.tools.iter().map(|t| t.name().to_owned()).collect();
    v.sort();
    v
}

fn vault_in(db: &anybot_store::Db) -> Vault {
    Vault::new(Arc::new(FileSource::new(db.path().parent().unwrap())))
}

async fn with_secret(name: &str) -> (crate::test_support::Setup, Toolbox) {
    let s = setup(name, 1).await;
    let vault = vault_in(&s.db);
    let new = NewSecret {
        kind: Kind::ServiceKey,
        name: "key".into(),
        env_name: None,
        hint: String::new(),
        bots: vec![],
        value: "sk-very-secret-0123".into(),
    };
    vault.add_secret(&s.db, new).await.unwrap();
    // a vault made now reads the key afresh, like the program does on start
    let toolbox = Toolbox::empty().with_vault(vault_in(&s.db));
    (s, toolbox)
}

#[test]
fn a_new_toolbox_is_empty_and_the_default_one_has_the_builtins() {
    assert!(names(&Toolbox::empty()).is_empty());
    assert_eq!(
        names(&Toolbox::default()),
        ["ask_user", "now", "react", "wait", "work_notes"]
    );
}

#[test]
fn registering_a_name_again_replaces_the_tool() {
    let mut b = Toolbox::empty();
    b.register(Arc::new(Named("x", "first")));
    b.register(Arc::new(Named("y", "other")));
    b.register(Arc::new(Named("x", "second")));
    assert_eq!(names(&b), ["x", "y"]);
    assert_eq!(b.find("x").unwrap().description(), "second");
}

#[test]
fn with_tools_adds_a_whole_set_and_find_misses_unknown_names() {
    let set: Vec<Arc<dyn Tool>> = vec![Arc::new(Named("a", "A")), Arc::new(Named("b", "B"))];
    let b = Toolbox::default().with_tools(set);
    assert_eq!(
        names(&b),
        ["a", "ask_user", "b", "now", "react", "wait", "work_notes"]
    );
    assert!(b.find("nope").is_none());
    assert_eq!(b.find("wait").unwrap().name(), "wait");
}

#[test]
fn debug_output_lists_the_tool_names() {
    let text = format!("{:?}", Toolbox::default());
    assert!(
        text.contains("Toolbox") && text.contains("now") && text.contains("wait"),
        "{text}"
    );
}

#[tokio::test]
async fn the_gate_can_be_swapped_and_is_the_one_in_front() {
    let allow = Toolbox::empty().with_gate(Arc::new(AllowAll));
    let call = {
        let (_tx, stop) = tokio::sync::watch::channel(false);
        crate::GateCall {
            bot_id: 1,
            thread_id: 1,
            turn_id: 1,
            step: 1,
            call_id: "c".into(),
            tool: "now".into(),
            category: None,
            args: json!({}),
            stop,
        }
    };
    assert!(matches!(allow.gate().check(&call).await, Verdict::Allow(_)));
    assert!(matches!(
        Toolbox::empty().gate().check(&call).await,
        Verdict::Deny(_)
    ));
}

#[tokio::test]
async fn without_a_vault_results_pass_through_unchanged() {
    let s = setup("toolbox-novault", 1).await;
    let (text, detail) = Toolbox::empty()
        .redact(&s.db, "sk-very-secret-0123", Some(json!({ "a": "b" })))
        .await;
    assert_eq!(text, "sk-very-secret-0123");
    assert_eq!(detail, Some(json!({ "a": "b" })));
}

#[tokio::test]
async fn a_vault_masks_secrets_in_the_text_and_in_every_string_of_the_detail() {
    let (s, toolbox) = with_secret("toolbox-mask").await;
    let detail = json!({ "diff": ["+ token sk-very-secret-0123"], "n": 3 });
    let (text, detail) = toolbox
        .redact(&s.db, "Authorization: sk-very-secret-0123 ok", Some(detail))
        .await;
    assert!(!text.contains("sk-very-secret"), "{text}");
    assert!(text.starts_with("Authorization: ") && text.ends_with(" ok"));
    let detail = detail.unwrap();
    assert!(!detail.to_string().contains("sk-very-secret"), "{detail}");
    assert_eq!(detail["n"], 3, "numbers are left alone");
}

#[tokio::test]
async fn a_vault_with_nothing_to_hide_leaves_the_result_and_a_missing_detail_alone() {
    let s = setup("toolbox-nothing", 1).await;
    let toolbox = Toolbox::empty().with_vault(vault_in(&s.db));
    let (text, detail) = toolbox.redact(&s.db, "plain text", None).await;
    assert_eq!((text.as_str(), detail), ("plain text", None));
}

// FR-sec-11
#[tokio::test]
async fn when_the_secrets_cannot_be_opened_the_result_is_withheld() {
    let (s, toolbox) = with_secret("toolbox-withheld").await;
    // the master key is damaged after the secret was stored
    std::fs::write(s.db.path().parent().unwrap().join("master.key"), "garbage").unwrap();
    let (text, detail) = toolbox
        .redact(
            &s.db,
            "sk-very-secret-0123",
            Some(json!({ "x": "sk-very-secret-0123" })),
        )
        .await;
    assert_eq!(text, crate::words::WITHHELD);
    assert!(detail.is_none(), "the detail goes too");
}

// FR-prov-10
#[tokio::test]
async fn offered_tools_carry_the_notes_of_the_tools_that_are_also_offered() {
    let s = setup("toolbox-offered", 1).await;
    let offered = Toolbox::default().offered(&s.db, s.bot).await;
    let wait = offered.iter().find(|t| t.name() == "wait").unwrap();
    assert!(wait.description().starts_with(crate::words::WAIT_DESC));
    let names: Vec<&str> = offered.iter().map(|t| t.name()).collect();
    assert_eq!(
        names,
        ["now", "wait", "work_notes", "react", "ask_user"],
        "registration order is kept"
    );
}

struct Unready;

impl Tool for Unready {
    fn name(&self) -> &str {
        "needs_a_program"
    }
    fn description(&self) -> &str {
        "x"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn ready(&self) -> bool {
        false
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok("x") })
    }
}

// FR-set-35
#[tokio::test]
async fn a_tool_this_computer_cannot_run_is_not_offered() {
    let s = setup("toolbox-unready", 1).await;
    let b = Toolbox::default().with_tools([
        Arc::new(Unready) as Arc<dyn Tool>,
        Arc::new(Named("n", "d")),
    ]);
    let names: Vec<String> = b
        .offered(&s.db, s.bot)
        .await
        .iter()
        .map(|t| t.name().to_owned())
        .collect();
    assert!(names.contains(&"n".to_owned()));
    assert!(!names.contains(&"needs_a_program".to_owned()));
}

struct OneSource(Arc<dyn Tool>);

impl crate::ToolSource for OneSource {
    fn tools_for<'a>(
        &'a self,
        _db: &'a anybot_store::Db,
        bot_id: i64,
    ) -> BoxFuture<'a, Vec<Arc<dyn Tool>>> {
        let tools = if bot_id == 1 {
            vec![self.0.clone()]
        } else {
            vec![]
        };
        Box::pin(async move { tools })
    }

    fn find(&self, name: &str) -> Option<Arc<dyn Tool>> {
        (self.0.name() == name).then(|| self.0.clone())
    }
}

struct Hider;

impl crate::Gate for Hider {
    fn check<'a>(&'a self, _call: &'a crate::GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("no".into()) })
    }

    fn hides(&self, _bot_id: i64, tool: &str) -> bool {
        tool == "mcp__s__hidden"
    }
}

#[tokio::test]
async fn a_source_adds_its_tools_for_the_bot_it_names_and_the_gate_can_hide_them() {
    let s = setup("toolbox-source", 1).await;
    let shown: Arc<dyn Tool> = Arc::new(Named("mcp__s__shown", "x"));
    let b = Toolbox::empty()
        .with_gate(Arc::new(AllowAll))
        .with_source(Arc::new(OneSource(shown.clone())));
    let offered = b.offered(&s.db, s.bot).await;
    assert!(offered.iter().any(|t| t.name() == "mcp__s__shown"));
    assert!(b.offered(&s.db, s.bot + 1).await.is_empty());
    assert!(b.find("mcp__s__shown").is_some());
    assert!(b.find("nothing").is_none());
    let hidden: Arc<dyn Tool> = Arc::new(Named("mcp__s__hidden", "x"));
    let b = Toolbox::empty()
        .with_gate(Arc::new(Hider))
        .with_source(Arc::new(OneSource(hidden)));
    assert!(b.offered(&s.db, s.bot).await.is_empty());
}

struct Kinded(&'static str, bool);

impl Tool for Kinded {
    fn name(&self) -> &str {
        self.0
    }
    fn description(&self) -> &str {
        ""
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn category(&self) -> Option<&str> {
        Some(self.0)
    }
    fn ready(&self) -> bool {
        self.1
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async { ToolOutput::ok("") })
    }
}

// INV-ability-1
#[tokio::test]
async fn a_category_is_either_offered_or_named_as_switched_off() {
    let s = setup("toolbox-off", 1).await;
    let kinds: Vec<Arc<dyn Tool>> = vec![
        Arc::new(Kinded("files", true)),
        Arc::new(Kinded("browser", true)),
        Arc::new(Kinded("screen", false)),
        Arc::new(Kinded("manage", true)),
    ];
    let b = Toolbox::empty().with_tools(kinds);
    for on in [[false, false], [true, false], [false, true], [true, true]] {
        for (cat, v) in ["files", "browser"].iter().zip(on) {
            let key = format!("bot.tools.{cat}");
            let to = anybot_store::Target::Bot(1);
            s.db.set_setting(&key, to, json!(v), "test").await.unwrap();
        }
        let offered = b.offered(&s.db, 1).await;
        let off = b.switched_off(&s.db, 1).await;
        for (cat, v) in ["files", "browser"].iter().zip(on) {
            assert_eq!(offered.iter().any(|t| t.name() == *cat), v, "{cat} {on:?}");
            assert_eq!(off.contains(cat), !v, "{cat} {on:?}");
        }
        assert!(!off.contains(&"screen"), "this computer cannot do it");
        assert!(!off.contains(&"manage"), "a Bot does not ask for that");
    }
}
