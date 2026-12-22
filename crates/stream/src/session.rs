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
use str0m::rtp::Extension;
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::broadcast::error::RecvError;

use crate::Error;
use crate::rate::Line;
use crate::streams::Viewer;

/// The UDP ports the video is served from, one per viewer.
pub const PORTS: std::ops::RangeInclusive<u16> = 7810..=7899;
/// A viewer that has not connected by then, or has been silent that long, is let go.
const CONNECT_WITHIN: Duration = Duration::from_secs(15);
const SILENT_FOR: Duration = Duration::from_secs(10);
/// How often `str0m` says how the line copes (browsers report about once a second; it is told soon after).
const REPORT: Duration = Duration::from_millis(250);

static CRYPTO: Once = Once::new();

async fn bind_v4() -> Result<(UdpSocket, u16), Error> {
    for port in PORTS {
        if let Ok(s) = UdpSocket::bind(("0.0.0.0", port)).await {
            return Ok((s, port));
        }
    }
    Err(Error::NoPort)
}

async fn bind_v6(skip: Option<u16>) -> Result<(UdpSocket, u16), Error> {
    for port in PORTS {
        if Some(port) == skip {
            continue;
        }
        if let Ok(s) = UdpSocket::bind(("::", port)).await {
            return Ok((s, port));
        }
    }
    Err(Error::NoPort)
}

struct Bound {
    socket: UdpSocket,
    local: SocketAddr,
}

struct Sockets {
    v4: Option<Bound>,
    v6: Option<Bound>,
}

impl Sockets {
    async fn bind(ips: &[IpAddr]) -> Result<(Self, Vec<SocketAddr>), Error> {
        let mut v4_ips = Vec::new();
        let mut v6_ips = Vec::new();
        for &ip in ips {
            match ip {
                IpAddr::V4(_) if !v4_ips.contains(&ip) => v4_ips.push(ip),
                IpAddr::V6(_) if !v6_ips.contains(&ip) => v6_ips.push(ip),
                _ => {}
            }
        }
        if v4_ips.is_empty() && v6_ips.is_empty() {
            return Err(Error::Offer("no address".to_owned()));
        }
        let mut candidates = Vec::new();
        let v4 = if let Some(&first) = v4_ips.first() {
            let (socket, port) = bind_v4().await?;
            for ip in v4_ips {
                candidates.push(SocketAddr::new(ip, port));
            }
            Some(Bound {
                socket,
                local: SocketAddr::new(first, port),
            })
        } else {
            None
        };
        let skip = v4.as_ref().map(|b| b.local.port());
        let v6 = if let Some(&first) = v6_ips.first() {
            match bind_v6(skip).await {
                Ok((socket, port)) => {
                    for ip in v6_ips {
                        candidates.push(SocketAddr::new(ip, port));
                    }
                    Some(Bound {
                        socket,
                        local: SocketAddr::new(first, port),
                    })
                }
                // Keep serving IPv4 when the host has no IPv6 stack.
                Err(_) if v4.is_some() => None,
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        Ok((Self { v4, v6 }, candidates))
    }

    async fn send(&self, to: SocketAddr, data: &[u8]) {
        let target = match to {
            SocketAddr::V4(_) => self.v4.as_ref(),
            SocketAddr::V6(_) => self.v6.as_ref(),
        };
        if let Some(b) = target {
            let _ = b.socket.send_to(data, to).await;
        }
    }

    async fn recv<'a>(
        &self,
        buf4: &'a mut [u8],
        buf6: &'a mut [u8],
    ) -> std::io::Result<(&'a [u8], SocketAddr, SocketAddr)> {
        match (&self.v4, &self.v6) {
            (Some(v4), Some(v6)) => tokio::select! {
                r = v4.socket.recv_from(buf4) => r.map(|(n, src)| (&buf4[..n], src, v4.local)),
                r = v6.socket.recv_from(buf6) => r.map(|(n, src)| (&buf6[..n], src, v6.local)),
            },
            (Some(v4), None) => v4
                .socket
                .recv_from(buf4)
                .await
                .map(|(n, src)| (&buf4[..n], src, v4.local)),
            (None, Some(v6)) => v6
                .socket
                .recv_from(buf6)
                .await
                .map(|(n, src)| (&buf6[..n], src, v6.local)),
            (None, None) => std::future::pending().await,
        }
    }
}

/// Accept the browser's `offer` (SDP text) for `viewer` and return the answer (SDP text). The video is
/// sent from a UDP port of ours, announced as `ips` (the addresses the browser reached this server by).
pub async fn answer(offer: &str, viewer: Viewer, ips: &[IpAddr]) -> Result<String, Error> {
    CRYPTO.call_once(|| str0m::crypto::from_feature_flags().install_process_default());
    let offer = SdpOffer::from_sdp_string(offer).map_err(|e| Error::Offer(e.to_string()))?;
    let (sockets, candidates) = Sockets::bind(ips).await?;
    let mut rtc = Rtc::builder()
        .set_stats_interval(Some(REPORT))
        // the number Chrome offers it under; the answer takes the browser's own when it differs
        .set_extension(5, Extension::PlayoutDelay)
        .build(Instant::now());
    for addr in candidates {
        let c = Candidate::host(addr, "udp").map_err(|e| Error::Offer(e.to_string()))?;
        rtc.add_local_candidate(c);
    }
    let answer = rtc
        .sdp_api()
        .accept_offer(offer)
        .map_err(|e| Error::Offer(e.to_string()))?;
    tokio::spawn(drive(rtc, sockets, viewer));
    Ok(answer.to_sdp_string())
}

/// What the loop learned from `str0m`'s events.
struct Link {
    line: Line,
    mid: Option<Mid>,
    connected: bool,
    seen_key: bool,
    over: bool,
}

impl Link {
    fn new(now: Instant) -> Self {
        Self {
            line: Line::new(now),
            mid: None,
            connected: false,
            seen_key: false,
            over: false,
        }
    }

    /// A viewer starts from a key picture after it has connected, never on a delta whose key was dropped before connect.
    fn accept_au(&mut self, key: bool) -> bool {
        if !self.connected {
            return false;
        }
        self.seen_key |= key;
        self.seen_key
    }
}

fn event(link: &mut Link, viewer: &Viewer, ev: Event) {
    match ev {
        Event::IceConnectionStateChange(IceConnectionState::Disconnected) => link.over = true,
        Event::Connected => {
            link.connected = true;
            link.seen_key = false;
            viewer.want_key();
        }
        Event::MediaAdded(m) if m.kind == MediaKind::Video => link.mid = Some(m.mid),
        Event::KeyframeRequest(_) => viewer.want_key(),
        Event::MediaEgressStats(s) => {
            // a report the browser did not send says nothing
            if let (Some(rtt), Some(loss)) = (s.rtt, s.loss) {
                link.line.heard(rtt, loss, Instant::now());
                viewer.wants(link.line.step());
            }
        }
        _ => {}
    }
}

/// Send what `str0m` has to send and read its events; the time it wants to be woken at.
async fn flush(
    rtc: &mut Rtc,
    sockets: &Sockets,
    link: &mut Link,
    viewer: &Viewer,
) -> Option<Instant> {
    loop {
        match rtc.poll_output() {
            Ok(Output::Timeout(t)) => return Some(t),
            Ok(Output::Transmit(t)) => sockets.send(t.destination, &t.contents).await,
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
    // a browser keeps a picture back to even out the next ones: on a screen that seldom changes that was up to 0.4 s
    // after it came. None at all means it is shown the moment it is there.
    let w = w.playout_delay(MediaTime::ZERO, MediaTime::ZERO);
    let _ = w.write(
        pt,
        au.at,
        MediaTime::new(ticks, Frequency::NINETY_KHZ),
        au.data.clone(),
    );
}

async fn drive(mut rtc: Rtc, sockets: Sockets, mut viewer: Viewer) {
    let (base, mut heard) = (Instant::now(), Instant::now());
    let mut link = Link::new(Instant::now());
    let (mut buf4, mut buf6) = (vec![0u8; 2000], vec![0u8; 2000]);
    while !link.over {
        let Some(wake) = flush(&mut rtc, &sockets, &mut link, &viewer).await else {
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
            got = sockets.recv(&mut buf4, &mut buf6) => match got {
                Ok((pkt, source, destination)) => {
                    heard = Instant::now();
                    pkt.try_into().ok().map(|contents| {
                        Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents })
                    })
                }
                Err(_) => return,
            },
            au = viewer.rx.recv() => {
                match au {
                    Ok(au) => {
                        if link.accept_au(au.key) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframe_seen_before_connected_does_not_unlock_delta_frames() {
        let mut link = Link::new(Instant::now());
        // A keyframe arriving before ICE/DTLS connects is discarded and must not mark seen_key.
        assert!(!link.accept_au(true));
        assert!(!link.seen_key);
        link.connected = true;
        // Delta frames after connect stay gated until a post-connect keyframe arrives.
        assert!(!link.accept_au(false));
        assert!(link.accept_au(true));
        assert!(link.accept_au(false));
    }
}
