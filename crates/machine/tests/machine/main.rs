//! A hand and a host over real TLS and WebSocket on this computer: pairing, the handshake, the heartbeat.

mod asks;
mod bug_props;
mod calls;
#[cfg(test)]
mod fake_hand;
#[cfg(test)]
mod fake_host;
mod files;
mod jobs;
mod live;
mod live_tab;
mod pairing;
mod recheck;
mod screen;
mod shut;
mod support;
mod update;
mod use_machine;
