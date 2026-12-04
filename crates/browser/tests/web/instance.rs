//! The browser starts on a profile folder, opens a tab, loads a local page and shuts down.

use anybot_browser::Instance;
use serde_json::json;

use super::common::{Site, browser_or_skip, temp_profile};

#[tokio::test]
async fn a_started_browser_loads_a_local_page_and_quits() {
    let Some(exe) = browser_or_skip("a_started_browser_loads_a_local_page_and_quits") else {
        return;
    };
    let site = Site::start().await;
    let dir = temp_profile("instance");
    let mut inst = Instance::start(&exe, &dir).await.unwrap();
    assert!(inst.alive());
    let tab = inst.open_tab().await.unwrap();
    let cdp = inst.cdp();
    let s = Some(tab.session.as_str());
    // a new page is held at its start until it is told to run
    cdp.call("Runtime.runIfWaitingForDebugger", json!({}), s)
        .await
        .unwrap();
    cdp.call("Page.enable", json!({}), s).await.unwrap();
    let mut events = cdp.subscribe();
    cdp.call("Page.navigate", json!({"url": site.url("index.html")}), s)
        .await
        .unwrap();
    loop {
        let ev = events.recv().await.unwrap();
        if ev.method == "Page.loadEventFired" && ev.session.as_deref() == s {
            break;
        }
    }
    let got = cdp
        .call(
            "Runtime.evaluate",
            json!({"expression": "document.title", "returnByValue": true}),
            s,
        )
        .await
        .unwrap();
    assert_eq!(got["result"]["value"], "Index page");
    inst.close_tab(&tab.target_id).await;
    inst.shutdown().await;
    // the profile folder stays after the browser quits
    assert!(dir.join("DevToolsActivePort").exists() || dir.join("Default").exists());
}
