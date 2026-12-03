//! The check before publishing (FR-br-19): a model reads the words first; when it cannot, the person decides.

use anybot_tools::ToolContext;
use serde_json::json;

use crate::error::{Error, Result};
use crate::pool::Browser;
use crate::words;

/// The card's choice that sends the words anyway (the web turns the code into words).
pub const SEND_ANYWAY: &str = "@i18n:{\"code\":\"post_check_send\"}";
/// The card's choice that keeps the words back.
pub const KEEP_BACK: &str = "@i18n:{\"code\":\"post_check_stop\"}";

fn question(why: &str) -> String {
    let params = json!({ "why": why });
    format!(
        "@i18n:{}",
        json!({ "code": "post_check_failed", "params": params })
    )
}

/// Run the check on `text`. `Ok` means go on to send.
pub(super) async fn run(browser: &Browser, ctx: &ToolContext, text: &str) -> Result<()> {
    let Some(check) = browser.post_check() else {
        return Ok(());
    };
    match check.check(ctx.bot_id, text).await {
        Ok(None) => Ok(()),
        Ok(Some(why)) => Err(Error::Other(words::check_refused(&why))),
        Err(why) => ask_what_now(browser, ctx, &why).await,
    }
}

/// The check could not run: show the question card and send only if the person says so.
async fn ask_what_now(browser: &Browser, ctx: &ToolContext, why: &str) -> Result<()> {
    let Some(questions) = browser.questions() else {
        return Err(Error::Other(words::CHECK_NO_CARD.to_owned()));
    };
    let choices = vec![SEND_ANYWAY.to_owned(), KEEP_BACK.to_owned()];
    match questions
        .ask_card(question(why), choices, ctx.clone())
        .await
    {
        Ok(a) if a == SEND_ANYWAY => Ok(()),
        Ok(_) => Err(Error::Other(words::CHECK_NOT_SENT.to_owned())),
        Err(e) => Err(Error::Other(e)),
    }
}
