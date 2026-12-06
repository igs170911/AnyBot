//! The real Chromium AnyBot downloads when the machine has none (#665): pinned zip, checksum,
//! unpack, start, open a page. The unpacked folder is kept in `target/browser-real-cache/`
//! after the first run so later runs do not download 200 MB again.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anybot_browser::{Browser, pin_for};
use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use anybot_tools::{PermitCheck, Questions};
use serde_json::json;

use super::common::{Site, ok};

fn none() -> Option<PathBuf> {
    None
}

fn cache() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/browser-real-cache")
}

#[tokio::test]
#[ignore = "downloads about 200 MB once (cached under target/); run by check-all"]
async fn real_a_chromium_downloaded_after_asking_opens_a_page() {
    let Some(pin) = pin_for(std::env::consts::OS, std::env::consts::ARCH) else {
        eprintln!("no download for this platform");
        return;
    };
    let folder = format!("{}-{}", pin.version, pin.plat);
    let setup = setup("real-download", 0).await;
    let questions = Questions::default();
    let browser = Browser::new(setup.db.clone(), Arc::new(AllowAll))
        .with_finder(none)
        .with_questions(questions.clone());
    let browsers = anybot_tools::paths::data_dir(&setup.db).join("browsers");
    let kept = cache().join(&folder);
    let cached = kept.is_dir();
    if cached {
        ok(std::fs::create_dir_all(&browsers), "browsers folder");
        ok(
            std::os::unix::fs::symlink(ok(kept.canonicalize(), "cache"), browsers.join(&folder)),
            "link the cache",
        );
    }
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = browser.tools(&check).remove(0);
    let (ctx, _stop) = setup.ctx("call-1");
    let answering = tokio::spawn({
        let (q, thread) = (questions.clone(), setup.thread);
        let text = format!(
            "@i18n:{}",
            json!({ "code": "browser_get_download", "params": { "mb": pin.size.div_ceil(1_000_000) } })
        );
        async move {
            for _ in 0..1200 {
                if q.answer(thread, text.clone()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    });
    let site = Site::start().await;
    let out = tool
        .run(json!({"action": "open", "url": site.url("form.html")}), ctx)
        .await;
    answering.abort();
    assert!(!out.is_error, "{}", out.text);
    browser
        .end_turn(anybot_browser::Owner {
            bot_id: setup.bot,
            thread_id: setup.thread,
            turn_id: 1,
        })
        .await;
    if !cached {
        ok(std::fs::create_dir_all(cache()), "cache folder");
        ok(
            std::fs::rename(browsers.join(&folder), &kept),
            "keep the download",
        );
    }
}
