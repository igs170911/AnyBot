//! Property tests of the permit invariants (docs/INVARIANTS.md, INV-gate-*).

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
