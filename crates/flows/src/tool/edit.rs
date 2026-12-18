//! The changes the workflow tool makes to a picture (FR-wf-21): steps added
//! after a card (in between, or beside), changed, removed (the lines around
//! them joined up), lines drawn and taken away, sticky notes signed by the Bot.

use serde_json::Value;

use super::layout::{self, COL, ROW};
use crate::graph::{Graph, Judge, Kind, Node, NodeId, Port};
use crate::tool_words as w;

/// Who is asking, and the Bots and model services a step can name.
#[derive(Debug, Clone, Default)]
pub struct Who {
    /// The Bot calling.
    pub me: i64,
    /// Every Bot a card can name: id and name.
    pub bots: Vec<(i64, String)>,
    /// Every model service: id and name.
    pub providers: Vec<(i64, String)>,
    /// The calling Bot's own model, for a model card that names none.
    pub my_model: Option<(i64, String)>,
}

impl Who {
    /// A Bot's name.
    pub fn name(&self, id: i64) -> String {
        self.bots
            .iter()
            .find(|b| b.0 == id)
            .map_or_else(|| w::GONE_BOT.to_owned(), |b| b.1.clone())
    }

    /// The Bot named `name`; empty is the one asking.
    fn bot(&self, name: Option<&str>) -> Result<i64, String> {
        let n = name.unwrap_or("").trim();
        if n.is_empty() {
            return Ok(self.me);
        }
        self.bots
            .iter()
            .find(|b| b.1.trim().eq_ignore_ascii_case(n))
            .map(|b| b.0)
            .ok_or_else(|| {
                let names: Vec<String> = self.bots.iter().map(|b| b.1.clone()).collect();
                w::no_bot(n, &names)
            })
    }

    /// The model a model card asks: the one named, else the asker's own.
    fn model(&self, st: &Value) -> Result<(i64, String), String> {
        let model = txt(st, "model");
        let provider = txt(st, "provider");
        let mine = self.my_model.clone();
        let pid = if provider.is_empty() {
            mine.as_ref().map(|m| m.0)
        } else {
            let p = self
                .providers
                .iter()
                .find(|p| p.1.eq_ignore_ascii_case(&provider));
            Some(p.ok_or_else(|| w::no_provider(&provider))?.0)
        };
        let model = if model.is_empty() {
            mine.map(|m| m.1).unwrap_or_default()
        } else {
            model
        };
        match pid {
            Some(p) if !model.is_empty() => Ok((p, model)),
            _ => Err(w::NO_MODEL.to_owned()),
        }
    }
}

/// A string field, trimmed; empty when missing.
pub fn txt(v: &Value, k: &str) -> String {
    v[k].as_str().map(str::trim).unwrap_or("").to_owned()
}

fn need(kind: &str, field: &str, text: String) -> Result<String, String> {
    if text.is_empty() {
        Err(w::needs(kind, field))
    } else {
        Ok(text)
    }
}

/// One of the given texts, the first not empty.
fn either(st: &Value, a: &str, b: &str) -> String {
    let x = txt(st, a);
    if x.is_empty() { txt(st, b) } else { x }
}

/// The card a step of a call describes.
pub fn kind_of(st: &Value, who: &Who) -> Result<Kind, String> {
    let k = st["kind"].as_str().unwrap_or("bot").trim();
    Ok(match k {
        "prompt" => Kind::Prompt {
            text: need(k, "text", either(st, "text", "prompt"))?,
        },
        "material" => Kind::Material {
            files: strings(&st["files"]),
        },
        "bot" | "step" | "" => Kind::Bot {
            bot: who.bot(st["bot"].as_str())?,
            task: need("bot", "task", either(st, "task", "prompt"))?,
            files: st["hand_files"].as_bool() == Some(true),
        },
        "model" => {
            let (provider_id, model) = who.model(st)?;
            Kind::Model {
                provider_id,
                model,
                system: txt(st, "system"),
                prompt: need(k, "prompt", txt(st, "prompt"))?,
            }
        }
        "check" | "condition" => Kind::Check {
            judge: Judge::Bot {
                bot: who.bot(st["bot"].as_str())?,
            },
            condition: need("check", "condition", either(st, "condition", "prompt"))?,
        },
        "approve" => Kind::Approve {
            prompt: either(st, "prompt", "text"),
        },
        "output" => output(st, who)?,
        other => return Err(w::bad_kind(other)),
    })
}

fn output(st: &Value, who: &Who) -> Result<Kind, String> {
    let notify = st["notify"].as_bool() == Some(true);
    let save = st["save"].as_bool() == Some(true);
    // with nowhere named, it goes into the asker's chat
    let bot = if st["bot"].is_string() || !(notify || save) {
        Some(who.bot(st["bot"].as_str())?)
    } else {
        None
    };
    let mut text = txt(st, "text");
    if text.is_empty() {
        text = crate::words::RESULT_MARK.to_owned();
    }
    Ok(Kind::Output {
        bot,
        notify,
        save,
        text,
    })
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn port_of(v: &Value) -> Option<Port> {
    match v.as_str() {
        Some("yes") => Some(Port::Yes),
        Some("no") => Some(Port::No),
        _ => None,
    }
}

fn is_check(g: &Graph, id: NodeId) -> bool {
    g.node(id)
        .is_some_and(|n| matches!(n.kind, Kind::Check { .. }))
}

/// Add the `steps` of a call, each after the one it names or at the end;
/// the new cards' numbers go into `touched`. When `steps` is omitted or empty
/// and top-level `task` is provided, creates a single Bot step for `who.me` so
/// simple scheduled automations succeed in one call.
pub fn add_steps(
    g: &mut Graph,
    v: &Value,
    who: &Who,
    touched: &mut Vec<NodeId>,
) -> Result<(), String> {
    let items = v["steps"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if items.is_empty() {
        let task = txt(v, "task");
        if !task.is_empty() {
            let after = layout::end(g);
            let id = g.next_id();
            place(
                g,
                after,
                None,
                false,
                Node {
                    id,
                    x: 0.0,
                    y: 0.0,
                    kind: Kind::Bot {
                        bot: who.me,
                        task,
                        files: false,
                    },
                },
            );
            touched.push(id);
        }
        return Ok(());
    }
    for st in items {
        let kind = kind_of(st, who)?;
        let after = match st["after"].as_u64() {
            Some(a) if g.node(a).is_some() => a,
            Some(a) => return Err(w::no_step(a)),
            None => layout::end(g),
        };
        let port = port_of(&st["port"]).filter(|_| is_check(g, after));
        let id = g.next_id();
        place(
            g,
            after,
            port,
            st["branch"].as_bool() == Some(true),
            Node {
                id,
                x: 0.0,
                y: 0.0,
                kind,
            },
        );
        touched.push(id);
    }
    Ok(())
}

/// Put `node` after `after`: beside what `after` leads to, or in between
/// (what came after moves one column right).
fn place(g: &mut Graph, after: NodeId, port: Option<Port>, branch: bool, mut node: Node) {
    let way = port.unwrap_or(Port::Yes);
    let outs: Vec<NodeId> = g
        .lines_out(after)
        .iter()
        .filter(|e| !is_check(g, after) || e.way() == way)
        .map(|e| e.to)
        .collect();
    let (ax, ay) = g.node(after).map_or((0.0, 0.0), |n| (n.x, n.y));
    node.x = ax + COL;
    node.y = if branch && !outs.is_empty() {
        outs.iter()
            .filter_map(|o| g.node(*o))
            .map(|n| n.y)
            .fold(ay, f64::max)
            + ROW
    } else {
        ay
    };
    if !branch {
        let below: Vec<NodeId> = g
            .nodes
            .iter()
            .filter(|n| outs.iter().any(|o| *o == n.id || g.reaches(*o, n.id)))
            .map(|n| n.id)
            .collect();
        for n in g.nodes.iter_mut().filter(|n| below.contains(&n.id)) {
            n.x += COL;
        }
        g.edges
            .retain(|e| !(e.from == after && outs.contains(&e.to)));
    }
    let id = node.id;
    g.nodes.push(node);
    g.edges.push(crate::graph::Edge {
        from: after,
        to: id,
        port,
    });
    if !branch {
        for o in outs {
            let _ = g.connect(id, o, None);
        }
    }
}

/// Take steps and notes away; the lines before and after a step join up.
pub fn remove(g: &mut Graph, v: &Value, said: &mut Vec<String>) -> Result<(), String> {
    for r in v["remove"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
    {
        if g.node(r)
            .is_some_and(|n| matches!(n.kind, Kind::Trigger { .. }))
        {
            return Err(w::TRIGGER_STAYS.to_owned());
        }
        if g.node(r).is_some() {
            let ins: Vec<_> = g
                .edges
                .iter()
                .filter(|e| e.to == r)
                .map(|e| (e.from, e.port))
                .collect();
            let outs: Vec<NodeId> = g.lines_out(r).iter().map(|e| e.to).collect();
            g.remove(r).map_err(|e| w::broken(&e.to_string()))?;
            for (a, port) in &ins {
                for b in &outs {
                    let _ = g.connect(*a, *b, *port);
                }
            }
        } else if g.notes.iter().any(|n| n.id == r) {
            g.notes.retain(|n| n.id != r);
        } else {
            return Err(w::no_step(r));
        }
        said.push(w::said::removed(r));
    }
    Ok(())
}

fn pair(p: &Value) -> (u64, u64) {
    (p[0].as_u64().unwrap_or(0), p[1].as_u64().unwrap_or(0))
}

/// Take lines away.
pub fn disconnect(g: &mut Graph, v: &Value, said: &mut Vec<String>) -> Result<(), String> {
    for p in v["disconnect"].as_array().into_iter().flatten() {
        let (a, b) = pair(p);
        let n = g.edges.len();
        g.edges.retain(|e| !(e.from == a && e.to == b));
        if g.edges.len() == n {
            return Err(w::no_line(a, b));
        }
        said.push(w::said::unlinked(a, b));
    }
    Ok(())
}

/// Draw lines.
pub fn connect(g: &mut Graph, v: &Value, said: &mut Vec<String>) -> Result<(), String> {
    for p in v["connect"].as_array().into_iter().flatten() {
        let (a, b) = pair(p);
        for id in [a, b] {
            if g.node(id).is_none() {
                return Err(w::no_step(id));
            }
        }
        g.connect(a, b, port_of(&p[2]))
            .map_err(|_| w::cannot_connect(a, b))?;
        said.push(w::said::linked(a, b));
    }
    Ok(())
}

/// Change steps: only the fields given.
pub fn change(
    g: &mut Graph,
    v: &Value,
    who: &Who,
    touched: &mut Vec<NodeId>,
    said: &mut Vec<String>,
) -> Result<(), String> {
    for c in v["change"].as_array().into_iter().flatten() {
        let id = c["step"].as_u64().unwrap_or(0);
        let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) else {
            return Err(w::no_step(id));
        };
        patch(&mut n.kind, c, who)?;
        touched.push(id);
        said.push(w::said::changed(id));
    }
    Ok(())
}

fn set(field: &mut String, c: &Value, keys: &[&str]) {
    if let Some(t) = keys.iter().find_map(|k| c[*k].as_str()) {
        *field = t.trim().to_owned();
    }
}

fn patch(k: &mut Kind, c: &Value, who: &Who) -> Result<(), String> {
    let bot = c["bot"].as_str().map(|b| who.bot(Some(b))).transpose()?;
    match k {
        Kind::Trigger { .. } => return Err(w::TRIGGER_BY_SCHEDULE.to_owned()),
        Kind::Prompt { text } => set(text, c, &["text", "prompt"]),
        Kind::Material { files } => {
            if c["files"].is_array() {
                *files = strings(&c["files"]);
            }
        }
        Kind::Bot {
            bot: b,
            task,
            files,
        } => {
            *b = bot.unwrap_or(*b);
            set(task, c, &["task", "prompt"]);
            *files = c["hand_files"].as_bool().unwrap_or(*files);
        }
        Kind::Model {
            model,
            system,
            prompt,
            ..
        } => {
            set(model, c, &["model"]);
            set(system, c, &["system"]);
            set(prompt, c, &["prompt"]);
        }
        Kind::Check { judge, condition } => {
            if let Some(b) = bot {
                *judge = Judge::Bot { bot: b };
            }
            set(condition, c, &["condition", "prompt"]);
        }
        Kind::Approve { prompt } => set(prompt, c, &["prompt", "text"]),
        Kind::Output {
            bot: b,
            notify,
            save,
            text,
        } => {
            *b = bot.or(*b);
            *notify = c["notify"].as_bool().unwrap_or(*notify);
            *save = c["save"].as_bool().unwrap_or(*save);
            set(text, c, &["text"]);
        }
    }
    Ok(())
}

/// The sticky colours (the web's `STICKY`).
const STICKY: [&str; 6] = ["orange", "yellow", "green", "blue", "pink", "grey"];

/// Put the call's sticky notes up, signed with the asking Bot's name (FR-wf-14).
pub fn add_notes(
    g: &mut Graph,
    v: &Value,
    who: &Who,
    touched: &mut Vec<NodeId>,
) -> Result<usize, String> {
    let mut n = 0;
    for note in v["notes"].as_array().into_iter().flatten() {
        let text = txt(note, "text");
        if text.is_empty() {
            return Err(w::NOTE_NEEDS_TEXT.to_owned());
        }
        let near = note["near"].as_u64();
        if let Some(s) = near.filter(|s| g.node(*s).is_none()) {
            return Err(w::no_step(s));
        }
        let color = txt(note, "color");
        let color = STICKY
            .iter()
            .find(|c| c.eq_ignore_ascii_case(&color))
            .copied()
            .unwrap_or("yellow");
        let id = g.next_id();
        let spot = layout::note_spot(g, near);
        g.notes
            .push(layout::sticky(id, spot, &text, color, &who.name(who.me)));
        touched.push(id);
        n += 1;
    }
    Ok(n)
}
