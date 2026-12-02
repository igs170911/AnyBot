//! The event formats as TypeScript, for `web/src/lib/generated/events.ts`.

use std::fmt::Write as _;

use super::{EVENTS, Field, Need, Ty};

fn ts_type(ty: Ty) -> &'static str {
    match ty {
        Ty::Str => "string",
        Ty::Int | Ty::Num => "number",
        Ty::Bool => "boolean",
        Ty::Strs => "string[]",
        Ty::Obj => "Record<string, unknown>",
        Ty::Arr => "unknown[]",
        Ty::Any => "unknown",
        Ty::Ts(t) => t,
    }
}

/// `tool.call` → `ToolCallBody`.
pub(crate) fn body_name(kind: &str) -> String {
    let mut out = String::new();
    for part in kind.split(['.', '_']) {
        let mut cs = part.chars();
        if let Some(c) = cs.next() {
            out.extend(c.to_uppercase());
            out.push_str(cs.as_str());
        }
    }
    out.push_str("Body");
    out
}

fn field_line(f: &Field) -> String {
    let ty = ts_type(f.ty);
    match f.need {
        Need::Always => format!("  {}: {ty};\n", f.name),
        Need::Nullable => format!("  {}: {ty} | null;\n", f.name),
        Need::Optional => format!("  {}?: {ty} | null;\n", f.name),
    }
}

/// The whole generated file: one body type per kind, a map from kind to
/// body type, and the format versions.
pub fn events_ts() -> String {
    let mut out = String::from(
        "// Generated from crates/core/src/events/kinds.rs by `make gen-types`. Do not edit.\n\n",
    );
    for d in EVENTS {
        let _ = writeln!(out, "/** `{}` (v{}): {} */", d.kind, d.version, d.doc);
        if d.fields.is_empty() {
            let _ = writeln!(
                out,
                "export type {} = Record<string, never>;\n",
                body_name(d.kind)
            );
            continue;
        }
        let _ = writeln!(out, "export type {} = {{", body_name(d.kind));
        for f in d.fields {
            out.push_str(&field_line(f));
        }
        out.push_str("};\n\n");
    }
    out.push_str("/** The body of each kind of event. */\nexport type EventBodies = {\n");
    for d in EVENTS {
        let _ = writeln!(out, "  \"{}\": {};", d.kind, body_name(d.kind));
    }
    out.push_str("};\n\nexport type EventKind = keyof EventBodies;\n\n");
    out.push_str("/** Format version of each kind (the `v` of its events). */\n");
    out.push_str("export const EVENT_VERSIONS: Record<EventKind, number> = {\n");
    for d in EVENTS {
        let _ = writeln!(out, "  \"{}\": {},", d.kind, d.version);
    }
    out.push_str("};\n");
    out
}
