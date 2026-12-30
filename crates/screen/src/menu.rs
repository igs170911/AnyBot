//! `menu` (#699, OLD AnyBot's `menu_click`): open a menu path such as ["File", "Save As…"] in one call, each item by
//! its name on the screen, waiting for the next level to come up. An item that is not there stops it, with the items
//! that are, so the Bot picks one instead of looking again.

use anybot_tools::ToolContext;
use serde_json::Value;

use crate::act::{Hit, facts, send};
use crate::backend::Act;
use crate::screen::{Screen, Seen};
use crate::table::Numbered;
use crate::words;

/// Most looks given to a menu level to come up after the click that opens it.
const TRIES: usize = 4;
/// Most items named back when one is not found.
const MOST_NAMED: usize = 20;

/// A menu label as it is compared: without case, the mnemonic marks (`_File`, `&File`) or a trailing ellipsis.
fn plain(label: &str) -> String {
    let lower = label.trim().to_lowercase().replace(['_', '&'], "");
    lower
        .trim_end_matches('…')
        .trim_end_matches("...")
        .trim()
        .to_owned()
}

fn is_menu(e: &Numbered) -> bool {
    e.el.role.to_lowercase().contains("menu")
}

/// The one element of `seen` named `label` (a menu entry first when more have that name), or the names to choose from.
pub(crate) fn item(seen: &Seen, label: &str) -> Result<Hit, Vec<String>> {
    let want = plain(label);
    let named = |exact: bool| -> Vec<&Numbered> {
        seen.view
            .0
            .iter()
            .filter(|e| {
                let name = plain(&e.el.name);
                !name.is_empty()
                    && if exact {
                        name == want
                    } else {
                        name.contains(&want)
                    }
            })
            .collect()
    };
    // one by that name; of several, the first menu entry
    let pick = |list: Vec<&Numbered>| -> Option<Numbered> {
        if let [one] = list.as_slice() {
            return Some((*one).clone());
        }
        list.into_iter().find(|e| is_menu(e)).cloned()
    };
    let found = pick(named(true)).or_else(|| {
        if want.is_empty() {
            None
        } else {
            pick(named(false))
        }
    });
    match found {
        Some(e) => {
            let at = e.el.rect.center();
            Ok(Hit {
                at,
                shown: at,
                el: Some(e),
            })
        }
        None => {
            let menus: Vec<&Numbered> = seen.view.0.iter().filter(|e| is_menu(e)).collect();
            let from = if menus.is_empty() {
                seen.view.0.iter().collect()
            } else {
                menus
            };
            Err(from
                .iter()
                .map(|e| e.el.name.trim().to_owned())
                .filter(|n| !n.is_empty())
                .take(MOST_NAMED)
                .collect())
        }
    }
}

/// The look once the level with `label` came up, or the last one tried.
async fn level(s: &Screen, ctx: &ToolContext, label: &str) -> Result<Seen, String> {
    let mut seen = s.see(ctx, s.settled().await?).await;
    for _ in 1..TRIES {
        if item(&seen, label).is_ok() {
            break;
        }
        seen = s.see(ctx, s.settled().await?).await;
    }
    Ok(seen)
}

/// The labels of `args.path`.
fn path_of(args: &Value) -> Vec<String> {
    args.get("path")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Click the items of `args.path` in order; says what was done.
pub(crate) async fn run(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let path = path_of(args);
    if path.is_empty() {
        return Err(words::NEED_PATH.to_owned());
    }
    let mut done: Vec<String> = Vec::new();
    for (i, label) in path.iter().enumerate() {
        let seen = if i == 0 {
            s.look(ctx).await?
        } else {
            level(s, ctx, label).await?
        };
        let hit = item(&seen, label).map_err(|names| words::menu_missing(label, &done, &names))?;
        s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
        crate::posting::before(s, ctx, &seen, crate::posting::clicks_send(&hit)).await?;
        s.note_click(ctx.bot_id, hit.at);
        s.posting().whole.clicked(ctx.bot_id, None, false);
        send(
            s,
            Act::Click {
                at: hit.at,
                element: hit.el.map(|e| e.el),
                right: false,
                double: false,
                mods: Vec::new(),
            },
        )
        .await?;
        done.push(label.clone());
    }
    Ok(words::done(&words::menu_done(&done)))
}
