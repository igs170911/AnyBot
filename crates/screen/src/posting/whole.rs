//! Only whole words are sent: before a send, the box must hold everything the Bot put into it (INV-post-2), and no link
//! in it may be one of the notes' links cut short (INV-post-1). On 12-27 only the last line of a comment reached the
//! box, with half a link in it, and that was posted.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use anybot_store::{cut_link, links_in};
use anybot_tools::ToolContext;

use super::editable;
use crate::act::one_line;
use crate::backend::Element;
use crate::keys::{ALT, CTRL, SUPER, parse_combo};
use crate::post_words as pw;
use crate::values::THING;

mod unread;
pub(crate) use unread::Way;

/// So many letters in a row of a line that is not whole say that it was meant for this box.
const RUN: usize = 12;
/// A box with fewer letters than this says nothing about what was meant for it.
const FEW: usize = 4;

/// Something the Bot typed or pasted since the last send.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    text: String,
    /// The field it went into: the one named, else the one last clicked.
    field: Option<String>,
    /// Nothing else was clicked since, so it must be in the box that is sent.
    sure: bool,
}

#[derive(Debug, Default)]
struct Put {
    pieces: Vec<Piece>,
    /// The element last clicked.
    focus: Option<String>,
    /// The focus is in a search box or the address bar: what is typed there is no draft.
    elsewhere: bool,
    /// That place is the page's find bar: once closed, the focus is back on the page.
    finding: bool,
    /// The Bot was told that the box cannot be read.
    told: bool,
    /// The same while nothing can be read at all.
    unread: unread::Unread,
}

impl Put {
    /// Nothing is awaited in a box any more; that no words are left where they cannot be seen is told apart.
    fn done(&mut self) {
        *self = Self {
            unread: self.unread,
            ..Self::default()
        };
    }
}

/// What each Bot put into the boxes in front of it.
#[derive(Default)]
pub(crate) struct Whole(Mutex<HashMap<i64, Put>>);

impl Whole {
    fn with<T>(&self, bot: i64, f: impl FnOnce(&mut Put) -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f(all.entry(bot).or_default())
    }

    /// Everything before is done with: it was sent, taken out again, or its page was left.
    pub(crate) fn clear(&self, bot: i64) {
        self.with(bot, |p| *p = Put::default());
    }

    /// `el` was clicked: what was typed before it may belong to something else.
    pub(crate) fn clicked(&self, bot: i64, el: Option<&Element>, double: bool) {
        let key = el.map(|e| e.key.as_str());
        self.with(bot, |p| {
            if double {
                p.pieces.clear();
            } else if key.is_none() || key != p.focus.as_deref() {
                p.pieces.iter_mut().for_each(|x| x.sure = false);
            }
            p.focus = key.map(str::to_owned);
            p.elsewhere = el.is_some_and(|e| one_line(e) && !editable(e));
            p.finding = false;
            p.unread.clicked(p.elsewhere);
        });
    }

    /// `text` is typed or pasted into `into`, or into whatever has the focus. Told before it is done: typing that is
    /// stopped half way leaves half of it in the box. `false`: it goes to a search box or the address bar, it is no
    /// draft (INV-post-7).
    pub(crate) fn put(&self, bot: i64, text: &str, into: Option<&Element>, replace: bool) -> bool {
        if into.is_some() {
            self.clicked(bot, into, false);
        }
        self.with(bot, |p| {
            p.unread.put(text);
            if p.elsewhere {
                if text.ends_with('\n') {
                    p.done();
                }
                return false;
            }
            let field = p.focus.clone();
            if replace {
                p.pieces.retain(|x| x.field != field);
            }
            p.told = false;
            p.pieces.push(Piece {
                text: text.to_owned(),
                field,
                sure: true,
            });
            true
        })
    }

    /// `combo` was pressed: some keys take text out again or leave the page, others move somewhere else.
    pub(crate) fn pressed(&self, bot: i64, combo: &str) {
        const BACK_SPACE: u32 = 0xff08;
        const DELETE: u32 = 0xffff;
        const F5: u32 = 0xffc2;
        const RETURN: u32 = 0xff0d;
        const ESCAPE: u32 = 0xff1b;
        let Some(c) = parse_combo(combo) else { return };
        let ctrl = c.mods & (CTRL | SUPER) != 0;
        let letter = |all: &str| all.chars().any(|l| c.keysym == u32::from(l));
        if matches!(c.keysym, BACK_SPACE | DELETE | F5)
            || c.mods & ALT != 0
            || (ctrl && letter("axzwrAXZWR"))
        {
            self.with(bot, Put::done);
        } else if ctrl && letter("ltnkfLTNKF") {
            self.clicked(bot, None, false);
            self.with(bot, |p| {
                p.elsewhere = true;
                p.finding = letter("fF");
            });
        } else if c.keysym == ESCAPE {
            self.with(bot, |p| {
                if std::mem::take(&mut p.finding) {
                    p.elsewhere = false;
                }
            });
        } else if c.keysym == RETURN {
            self.with(bot, |p| {
                if p.elsewhere {
                    p.done();
                }
            });
        }
        self.with(bot, |p| p.unread.pressed(c));
    }

    /// Whether `way` may send words of `bot` that nobody can read back (INV-post-3).
    pub(crate) fn may_send(&self, bot: i64, way: Way) -> bool {
        self.with(bot, |p| p.unread.may_send(way))
    }
}

/// Whether `combo` pastes the clipboard.
pub(crate) fn paste_key(combo: &str) -> bool {
    parse_combo(combo).is_some_and(|c| {
        c.mods & (CTRL | SUPER) != 0
            && c.mods & ALT == 0
            && [u32::from('v'), u32::from('V')].contains(&c.keysym)
    })
}

/// The letters and digits of `text`: a box draws its own spaces, line ends and emoji.
fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether all letters of `part` come in `all` in the same order.
fn in_order(part: &str, all: &str) -> bool {
    let mut all = all.chars();
    part.chars().all(|c| all.any(|a| a == c))
}

/// Whether `line` comes in `have` with only something of the site's own in between: what the Bot put in itself (`own`,
/// every line of it) is no part of another line, it went into the middle of it (INV-post-5).
fn site_added(line: &str, have: &str, own: &[String]) -> bool {
    let others = own.iter().filter(|o| !line.contains(o.as_str()));
    let between = others.fold(vec![have], |parts, o| {
        parts
            .into_iter()
            .flat_map(|p| p.split(o.as_str()))
            .collect()
    });
    line.chars().count() >= RUN && between.iter().any(|part| in_order(line, part))
}

/// The first line of `text` that is not whole in the box, whose text is `shown` and its letters `have`; `own` is every
/// line the Bot put in. A site may put something in between (the full name of somebody mentioned), but not into a link.
/// The lines come one after another: a letter that ends one is not also the first of the next.
fn first_missing<'a>(text: &'a str, shown: &str, have: &str, own: &[String]) -> Option<&'a str> {
    let mut rest = have;
    let mut whole = |line: &str| {
        let want = plain(line);
        let linked = links_in(line).into_iter().all(|l| shown.contains(l));
        let after = rest.find(&want).and_then(|at| rest.get(at + want.len()..));
        rest = after.unwrap_or(rest);
        linked && (after.is_some() || site_added(&want, have, own))
    };
    text.lines().map(str::trim).find(|l| !whole(l))
}

/// Whether part of `text` is in the box `have`, and is not there because of the `whole` pieces.
fn partly(text: &str, have: &str, whole: &[String]) -> bool {
    let tells = |part: &str| have.contains(part) && !whole.iter().any(|w| w.contains(part));
    let of_line = |line: &str| {
        let line: Vec<char> = plain(line).chars().collect();
        !line.is_empty()
            && (tells(&line.iter().collect::<String>())
                || line
                    .windows(RUN)
                    .any(|w| tells(&w.iter().collect::<String>())))
    };
    let lost_letters = have.chars().count() >= FEW
        && in_order(have, &plain(text))
        && !whole.iter().any(|w| w.contains(have));
    lost_letters || text.lines().any(of_line)
}

/// The line of what the Bot put in that the box `field`, showing `shown`, does not hold whole.
fn lacking(shown: &str, field: Option<&str>, pieces: &[Piece]) -> Option<String> {
    let have = plain(shown);
    let lines = pieces.iter().flat_map(|p| p.text.lines()).map(plain);
    let own: Vec<String> = lines.filter(|l| !l.is_empty()).collect();
    let whole: Vec<String> = pieces
        .iter()
        .filter(|p| first_missing(&p.text, shown, &have, &own).is_none())
        .map(|p| plain(&p.text))
        .collect();
    pieces.iter().find_map(|p| {
        let line = first_missing(&p.text, shown, &have, &own)?;
        let meant = p.sure || (field.is_some() && p.field.as_deref() == field);
        (meant || partly(&p.text, &have, &whole)).then(|| line.to_owned())
    })
}

/// Refuse to send what is not whole. `box_in` is the box that is sent, when one can be seen, and `text` its words, else
/// what the Bot typed last.
pub(crate) async fn check(
    whole: &Whole,
    ctx: &ToolContext,
    box_in: Option<&Element>,
    text: &str,
) -> Result<(), String> {
    let known = ctx.db.note_links(ctx.bot_id).await;
    let known = known.map_err(|e| pw::links_unreadable(&e.to_string()))?;
    let shown = box_in.map_or("", Element::text);
    let shown = if shown.is_empty() { text } else { shown };
    if let Some((cut, link)) = cut_link(shown, &known) {
        return Err(anybot_store::cut_link_told(&cut, link));
    }
    let readable = box_in.is_some_and(|e| !e.text().contains(THING));
    whole.with(ctx.bot_id, |p| {
        if p.pieces.is_empty() {
            return Ok(());
        }
        if !readable {
            // nobody can tell for the Bot: it has to look itself, once
            let told = std::mem::replace(&mut p.told, true);
            return if told {
                Ok(())
            } else {
                Err(pw::BOX_UNREAD.to_owned())
            };
        }
        match lacking(shown, box_in.map(|e| e.key.as_str()), &p.pieces) {
            Some(line) => Err(pw::not_whole(&line)),
            None => Ok(()),
        }
    })
}

#[cfg(test)]
mod tests;
