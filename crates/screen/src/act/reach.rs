//! An element named that is scrolled out of sight (the desktop tells where it would be): the wheel is turned over the
//! middle of its window until it shows, so 「點下面的送出」 is one call and not a guess at how far to scroll.

use std::time::Duration;

use anybot_tools::ToolContext;

use super::{MAX_SCROLL, send};
use crate::backend::{Act, Beyond};
use crate::screen::{Facts, Screen};

/// Most turns of the wheel to get there.
const TURNS: usize = 12;
/// How far a notch is taken to go before one was seen, in pixels.
const NOTCH: f64 = 100.0;
/// How long a page glides after the wheel, looked at again and again until it rests.
const GLIDE: Duration = Duration::from_millis(150);
const GLIDES: usize = 6;

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// Nothing by that name is out of sight (or several are, and none is the one).
    No,
    /// It shows now.
    There,
    /// It is out of sight below (`true`) or above, and the wheel does not bring it.
    Stuck(bool),
}

/// The one of `found` that `name` means: the only one called just that, else the only one there is.
fn the_one(found: Vec<Beyond>, name: &str) -> Option<Beyond> {
    let want = name.trim().to_lowercase();
    let exact: Vec<Beyond> = found
        .iter()
        .filter(|b| b.name.trim().to_lowercase() == want)
        .cloned()
        .collect();
    let list = if exact.is_empty() { found } else { exact };
    <[Beyond; 1]>::try_from(list).ok().map(|[one]| one)
}

/// How far below the middle of its window it is (above: negative).
fn gap(b: &Beyond) -> i32 {
    b.rect.center().1 - b.window.center().1
}

/// The notches to turn for `gap` pixels when one goes `notch` far.
fn notches(gap: i32, notch: f64) -> i32 {
    let most = i32::try_from(MAX_SCROLL).unwrap_or(1);
    let n = ((f64::from(gap) / notch).round() as i32).clamp(-most, most);
    if n == 0 { gap.signum() } else { n }
}

/// Where it is once the page has stopped gliding; `None` when it shows.
async fn rested(s: &Screen, name: &str, from: &Beyond) -> Option<Beyond> {
    let mut last = from.clone();
    for i in 0..GLIDES {
        tokio::time::sleep(GLIDE.min(s.answer_wait())).await;
        let now = the_one(s.backend.beyond(name).await, name)?;
        let still = now.rect == last.rect;
        last = now;
        // a page may take a moment to begin
        if still && i > 0 {
            break;
        }
    }
    Some(last)
}

/// Scroll until the element called `name` shows, when it is out of sight in the window in front.
pub(super) async fn reach(s: &Screen, ctx: &ToolContext, name: &str) -> Result<Reach, String> {
    let Some(mut at) = the_one(s.backend.beyond(name).await, name) else {
        return Ok(Reach::No);
    };
    let front = s.front().await?;
    let f = Facts {
        app: front.program,
        title: front.title,
        text: String::new(),
    };
    s.ask(ctx, "operate", &f).await?;
    let mut notch = NOTCH;
    for _ in 0..TURNS {
        if *ctx.stop.borrow() {
            break;
        }
        let lines = notches(gap(&at), notch);
        let wheel = Act::Scroll {
            at: at.window.center(),
            lines,
        };
        send(s, wheel).await?;
        let Some(now) = rested(s, name, &at).await else {
            return Ok(Reach::There);
        };
        let moved = at.rect.y - now.rect.y;
        if moved == 0 {
            return Ok(Reach::Stuck(gap(&at) > 0));
        }
        notch = (f64::from(moved) / f64::from(lines)).clamp(10.0, 1000.0);
        at = now;
    }
    Ok(Reach::Stuck(gap(&at) > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Rect;
    use proptest::prelude::*;

    fn far(name: &str, y: i32) -> Beyond {
        Beyond {
            name: name.into(),
            rect: Rect {
                x: 0,
                y,
                w: 40,
                h: 20,
            },
            window: Rect {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
        }
    }

    #[test]
    fn the_one_meant_is_the_only_one_by_that_name() {
        let two = vec![far("Send later", 900), far("Send", 950)];
        assert_eq!(
            the_one(two.clone(), "send").map(|b| b.name).as_deref(),
            Some("Send")
        );
        assert_eq!(the_one(two, "sen"), None);
        assert_eq!(the_one(vec![far("a", 1), far("a", 2)], "a"), None);
        assert_eq!(the_one(Vec::new(), "a"), None);
    }

    proptest! {
        #[test]
        fn the_wheel_always_turns_towards_it_and_never_more_than_the_most(
            gap in prop_oneof![-9000i32..-1, 1i32..9000], notch in 10.0f64..1000.0,
        ) {
            let n = notches(gap, notch);
            prop_assert_eq!(n.signum(), gap.signum());
            prop_assert!(i64::from(n.abs()) <= MAX_SCROLL);
        }
    }
}
