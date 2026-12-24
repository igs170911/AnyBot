//! A workflow in words for the model: `show` (each card with its number and
//! where it leads, the notes, the last run) and one line of `list`.

use super::edit::Who;
use crate::graph::{Graph, Kind, NoteKind, Port};
use crate::tool_words as w;

/// `show`: the heading, each reachable card in run order, the loose ones, the notes.
pub fn describe(id: i64, name: &str, g: &Graph, who: &Who, last: Option<&str>) -> String {
    let bot = |b: i64| who.name(b);
    let mut out = vec![w::heading(id, name)];
    let line = |nid: u64| -> Option<String> {
        let n = g.node(nid)?;
        let outs = g.lines_out(nid);
        let to = |p: Port| -> Vec<String> {
            outs.iter()
                .filter(|e| e.way() == p)
                .map(|e| format!("#{}", e.to))
                .collect()
        };
        let check = matches!(n.kind, Kind::Check { .. });
        let next = w::leads(check, &to(Port::Yes), &to(Port::No));
        let what = w::card(&n.kind, &bot);
        Some(if next.is_empty() {
            format!("#{nid} {what}")
        } else {
            format!("#{nid} {what} → {next}")
        })
    };
    let order = g.order();
    out.extend(order.iter().filter_map(|n| line(*n)));
    let loose: Vec<String> = g
        .nodes
        .iter()
        .filter(|n| !order.contains(&n.id))
        .filter_map(|n| line(n.id))
        .collect();
    if !loose.is_empty() {
        out.push(w::loose(&loose));
    }
    let notes: Vec<String> = g
        .notes
        .iter()
        .filter(|n| {
            matches!(n.kind, NoteKind::Sticky | NoteKind::Text) && !n.text.trim().is_empty()
        })
        .map(|n| w::note(n.id, &n.text, &n.author))
        .collect();
    if !notes.is_empty() {
        out.push(w::notes(&notes));
    }
    if let Some(s) = last {
        out.push(w::last_run(s));
    }
    out.join("\n")
}

/// One line of `list`: number, name, steps, when it runs, the last run.
pub fn list_line(id: i64, name: &str, g: &Graph, last: Option<&str>) -> String {
    let webhook = matches!(
        g.trigger().map(|t| &t.kind),
        Some(crate::graph::Kind::Trigger {
            on: crate::graph::On::Webhook,
            ..
        })
    );
    let when = match g.schedule() {
        _ if g.watch().is_some() => g
            .watch()
            .map(|(p, r)| w::watching(p, r))
            .unwrap_or_default(),
        Some(r) => w::rule(r),
        None if webhook => w::WEBHOOK.to_owned(),
        None => w::MANUAL.to_owned(),
    };
    let steps = g.nodes.len().saturating_sub(1);
    let last = last.map(w::last_run).unwrap_or_default();
    w::list_line(id, name, steps, &when, &last)
}
