//! One browser looking at a screen over WebRTC: it sends an offer, gets an answer, and then receives the
//! shared H.264 video on a UDP port of ours (FR-scr-14). The packets are made by `str0m`, which does no I/O;
//! this file feeds it the socket and the access units.

use std::net::{IpAddr, SocketAddr};
use std::sync::Once;
use std::time::{Duration, Instant};

use str0m::change::SdpOffer;
use str0m::format::Codec;
use str0m::media::{Frequency, MediaKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::broadcast::error::RecvError;

use crate::Error;
use crate::streams::Viewer;

/// The UDP ports the video is served from, one per viewer.
pub const PORTS: std::ops::RangeInclusive<u16> = 7810..=7899;
/// A viewer that has not connected by then, or has been silent that long, is let go.
const CONNECT_WITHIN: Duration = Duration::from_secs(15);
const SILENT_FOR: Duration = Duration::from_secs(10);

static CRYPTO: Once = Once::new();

async fn bind() -> Result<(UdpSocket, u16), Error> {
    for port in PORTS {
        if let Ok(s) = UdpSocket::bind(("0.0.0.0", port)).await {
            return Ok((s, port));
        }
    }
    Err(Error::NoPort)
}

/// Accept the browser's `offer` (SDP text) for `viewer` and return the answer (SDP text). The video is
/// sent from a UDP port of ours, announced as `ips` (the addresses the browser reached this server by).
pub async fn answer(offer: &str, viewer: Viewer, ips: &[IpAddr]) -> Result<String, Error> {
    CRYPTO.call_once(|| str0m::crypto::from_feature_flags().install_process_default());
    let offer = SdpOffer::from_sdp_string(offer).map_err(|e| Error::Offer(e.to_string()))?;
    let (socket, port) = bind().await?;
    let mut rtc = Rtc::builder().build(Instant::now());
    let mut first = None;
    for ip in ips {
        let addr = SocketAddr::new(*ip, port);
        first.get_or_insert(addr);
        let c = Candidate::host(addr, "udp").map_err(|e| Error::Offer(e.to_string()))?;
        rtc.add_local_candidate(c);
    }
    let local = first.ok_or_else(|| Error::Offer("no address".to_owned()))?;
    let answer = rtc
        .sdp_api()
        .accept_offer(offer)
        .map_err(|e| Error::Offer(e.to_string()))?;
    tokio::spawn(drive(rtc, socket, local, viewer));
    Ok(answer.to_sdp_string())
}

/// What the loop learned from `str0m`'s events.
#[derive(Default)]
struct Link {
    mid: Option<Mid>,
    connected: bool,
    seen_key: bool,
    over: bool,
}

fn event(link: &mut Link, viewer: &Viewer, ev: Event) {
    match ev {
        Event::IceConnectionStateChange(IceConnectionState::Disconnected) => link.over = true,
        Event::Connected => {
            link.connected = true;
            viewer.want_key();
        }
        Event::MediaAdded(m) if m.kind == MediaKind::Video => link.mid = Some(m.mid),
        Event::KeyframeRequest(_) => viewer.want_key(),
        _ => {}
    }
}

/// Send what `str0m` has to send and read its events; the time it wants to be woken at.
async fn flush(
    rtc: &mut Rtc,
    socket: &UdpSocket,
    link: &mut Link,
    viewer: &Viewer,
) -> Option<Instant> {
    loop {
        match rtc.poll_output() {
            Ok(Output::Timeout(t)) => return Some(t),
            Ok(Output::Transmit(t)) => {
                let _ = socket.send_to(&t.contents, t.destination).await;
            }
            Ok(Output::Event(ev)) => event(link, viewer, ev),
            Err(_) => return None,
        }
    }
}

fn write(rtc: &mut Rtc, link: &Link, au: &crate::Au, base: Instant) {
    let Some(mid) = link.mid.filter(|_| link.connected) else {
        return;
    };
    let Some(w) = rtc.writer(mid) else { return };
    let Some(pt) = w
        .payload_params()
        .find(|p| p.spec().codec == Codec::H264)
        .map(|p| p.pt())
    else {
        return;
    };
    let ticks = au.at.saturating_duration_since(base).as_millis() as u64 * 90;
    let _ = w.write(
        pt,
        au.at,
        MediaTime::new(ticks, Frequency::NINETY_KHZ),
        au.data.clone(),
    );
}

async fn drive(mut rtc: Rtc, socket: UdpSocket, local: SocketAddr, mut viewer: Viewer) {
    let (base, mut heard) = (Instant::now(), Instant::now());
    let mut link = Link::default();
    let mut buf = vec![0u8; 2000];
    while !link.over {
        let Some(wake) = flush(&mut rtc, &socket, &mut link, &viewer).await else {
            return;
        };
        let silent = if link.connected {
            SILENT_FOR
        } else {
            CONNECT_WITHIN
        };
        if heard.elapsed() > silent {
            return;
        }
        let input = tokio::select! {
            got = socket.recv_from(&mut buf) => match got {
                Ok((n, source)) => {
                    heard = Instant::now();
                    (&buf[..n]).try_into().ok().map(|contents| {
                        Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents })
                    })
                }
                Err(_) => return,
            },
            au = viewer.rx.recv() => {
                match au {
                    Ok(au) => {
                        // a viewer starts from a key picture, and after missing some, again from one
                        link.seen_key |= au.key;
                        if link.seen_key {
                            write(&mut rtc, &link, &au, base);
                        }
                    }
                    Err(RecvError::Lagged(_)) => {
                        link.seen_key = false;
                        viewer.want_key();
                    }
                    Err(RecvError::Closed) => return,
                }
                None
            },
            () = tokio::time::sleep_until(tokio::time::Instant::from_std(wake)) => Some(Input::Timeout(Instant::now())),
        };
        if let Some(i) = input
            && rtc.handle_input(i).is_err()
        {
            return;
        }
    }
}
