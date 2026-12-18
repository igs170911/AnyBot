//! Property tests of the permit invariants (docs/INVARIANTS.md, INV-gate-*).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_tools::{BoxFuture, PermitCheck, Tool, ToolContext, ToolOutput, guarded};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::{PERMIT_TTL_MS, PermitError, Permits};

fn json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i32>().prop_map(Value::from),
        ".{0,12}".prop_map(Value::from),
    ];
    leaf.prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::btree_map("[a-z|.]{0,4}", inner, 0..4)
                .prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

const NOW: i64 = 1_700_000_000_000;

proptest! {
    // INV-gate-1: a permit verifies for the very call it was signed for (any bot, call id,
    // tool name and arguments) and says who it was for; nothing else about it matters.
    #[test]
    fn a_permit_verifies_for_the_call_it_was_signed_for(
        bot in any::<i64>(), call in ".{0,16}", tool in ".{0,16}", args in json_value(),
        dt in 0..PERMIT_TTL_MS,
    ) {
        let p = Permits::default();
        let permit = p.issue(bot, &call, &tool, &args, NOW);
        let claims = p.verify(permit.token(), &tool, &args, NOW + dt);
        let claims = claims.map_err(|e| TestCaseError::fail(format!("refused: {e:?}")))?;
        prop_assert_eq!((claims.bot_id, claims.call_id.as_str(), claims.tool.as_str()), (bot, call.as_str(), tool.as_str()));
    }

    // INV-gate-2: a permit never runs another tool or the same tool with other
    // arguments, and never after it ran out.
    #[test]
    fn a_permit_cannot_be_used_for_another_call(
        call in "[a-z0-9_]{1,8}", tool in "[a-z_]{1,8}", other_tool in "[a-z_]{1,8}",
        args in json_value(), other_args in json_value(), late in 1i64..1_000_000,
    ) {
        let p = Permits::default();
        let permit = p.issue(1, &call, &tool, &args, NOW);
        if other_tool != tool {
            prop_assert_eq!(p.verify(permit.token(), &other_tool, &args, NOW), Err(PermitError::WrongCall));
        }
        if other_args != args {
            prop_assert_eq!(p.verify(permit.token(), &tool, &other_args, NOW), Err(PermitError::WrongCall));
        }
        prop_assert_eq!(
            p.verify(permit.token(), &tool, &args, NOW + PERMIT_TTL_MS + late),
            Err(PermitError::Expired)
        );
    }

    // INV-gate-3: a token the gate did not sign (changed anywhere, made by another gate,
    // or made up) never verifies.
    #[test]
    fn a_changed_or_made_up_token_is_forged(
        pos in 0usize..10_000, flip in 1u8..16, junk in ".{0,40}",
    ) {
        let (a, b) = (Permits::default(), Permits::default());
        let args = json!({"command": "ls"});
        let token = a.issue(7, "c1", "shell", &args, NOW).token().to_owned();
        prop_assert_eq!(b.verify(&token, "shell", &args, NOW), Err(PermitError::Forged));
        prop_assert_eq!(a.verify(&junk, "shell", &args, NOW), Err(PermitError::Forged));
        let mut bytes = token.into_bytes();
        let at = pos % bytes.len();
        let old = bytes[at];
        if old != b'.' {
            let digit = char::from(old).to_digit(16).unwrap_or(0);
            let new = std::char::from_digit((digit + u32::from(flip)) % 16, 16).unwrap_or('0');
            bytes[at] = u8::try_from(new).unwrap_or(b'0');
            let changed = String::from_utf8(bytes).unwrap_or_default();
            prop_assert_eq!(a.verify(&changed, "shell", &args, NOW), Err(PermitError::Forged));
        }
    }
}

/// A tool that only counts how often it really ran.
struct Probe(Arc<AtomicUsize>);

impl Tool for Probe {
    fn name(&self) -> &str {
        "probe"
    }
    fn description(&self) -> &str {
        "test"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object" })
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { ToolOutput::ok("ran") })
    }
}

fn db() -> anybot_store::Db {
    static DB: std::sync::OnceLock<anybot_store::Db> = std::sync::OnceLock::new();
    DB.get_or_init(|| anybot_tools::test_support::temp_db("permit-probe"))
        .clone()
}

proptest! {
    // INV-gate-4: a tool behind the permit check never runs unless the permit was signed by
    // this gate for this Bot, this call, this tool and these very arguments; with any one of
    // them different (or no permit at all) it does not run, and refuses.
    #[test]
    fn a_guarded_tool_runs_only_with_a_permit_for_exactly_that_call(
        other_bot in any::<bool>(), other_call in any::<bool>(), other_args in any::<bool>(),
        unsigned in any::<bool>(), n in 0i32..5,
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let ran = Arc::new(AtomicUsize::new(0));
        let permits = Permits::default();
        let check: Arc<dyn PermitCheck> = Arc::new(permits.clone());
        let tools = guarded(vec![Arc::new(Probe(ran.clone())) as Arc<dyn Tool>], &check);
        let signed_args = json!({ "n": n });
        let permit = if unsigned {
            anybot_tools::Permit::unchecked()
        } else {
            permits.issue(7, "c1", "probe", &signed_args, super::super::now_ms())
        };
        let ctx = ToolContext {
            db: db(),
            bot_id: if other_bot { 8 } else { 7 },
            thread_id: 1,
            turn_id: 1,
            step: 1,
            call_id: if other_call { "c2" } else { "c1" }.into(),
            stop: tokio::sync::watch::channel(false).1,
            permit,
            sees: false,
            more: None,
        };
        let args = if other_args { json!({ "n": n + 1 }) } else { signed_args };
        let out = rt.block_on(tools[0].run(args, ctx));
        let same = !(other_bot || other_call || other_args || unsigned);
        prop_assert_eq!(ran.load(Ordering::SeqCst), usize::from(same));
        prop_assert_eq!(out.is_error, !same);
    }
}
