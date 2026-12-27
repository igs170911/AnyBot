//! Tests that drive a real Chromium against the local pages in `fixtures/` (NFR-br-7).

#[path = "web/check.rs"]
mod check;
#[path = "web/common.rs"]
mod common;
#[path = "web/gated.rs"]
mod gated;
#[path = "web/identity.rs"]
mod identity;
#[path = "web/instance.rs"]
mod instance;
#[path = "web/live.rs"]
mod live;
#[path = "web/perf.rs"]
mod perf;
#[path = "web/perf_input.rs"]
mod perf_input;
#[path = "web/person.rs"]
mod person;
#[path = "web/pool.rs"]
mod pool;
#[path = "web/popup.rs"]
mod popup;
#[path = "web/post.rs"]
mod post;
#[path = "web/real_download.rs"]
mod real_download;
#[path = "web/real_sites.rs"]
mod real_sites;
#[path = "web/refused.rs"]
mod refused;
#[path = "web/search.rs"]
mod search;
#[path = "web/secrets.rs"]
mod secrets;
#[path = "web/see.rs"]
mod see;
#[path = "web/steps.rs"]
mod steps;
#[path = "web/toolbar.rs"]
mod toolbar;
