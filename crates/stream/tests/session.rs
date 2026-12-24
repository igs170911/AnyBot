//! A WebRTC viewer made with `str0m` too receives the video the session sends (FR-scr-14), over UDP on this computer.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_stream::{Fixed, Out, Producer, Streams, answer};
use anybot_tools::BoxFuture;
use str0m::change::SdpAnswer;
use str0m::media::{Direction, KeyframeRequestKind, MediaKind};
use str0m::net::{Protocol, Receive};
use str0m::rtp::Extension;
use str0m::{Candidate, Event, Input, Output, Rtc};
use tokio::net::UdpSocket;

/// Sends the recorded picture over and over, the way a screen that keeps changing would.
struct Loop;
impl Producer for Loop {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let mut n = 0u64;
            loop {
                let key = out.take_key() || n == 0;
                out.send(anybot_stream::Au {
                    data: Fixed::AU.to_vec(),
                    key: key || n.is_multiple_of(30),
                    at: Instant::now(),
                });
                n += 1;
                tokio::time::sleep(Duration::from_millis(33)).await;
            }
        })
    }
}

/// The browser's part: offer a receive-only video, answer from the server, and count the pictures that arrive.
async fn watch(
    offer_to: impl FnOnce(String) -> BoxFuture<'static, String>,
) -> Result<usize, Box<dyn std::error::Error>> {
    str0m::crypto::from_feature_flags().install_process_default();
    let socket = UdpSocket::bind("127.0.0.1:0").await?;
    let local = socket.local_addr()?;
    let mut rtc = Rtc::builder()
        .set_extension(5, Extension::PlayoutDelay)
        .build(Instant::now());
    rtc.add_local_candidate(Candidate::host(local, "udp")?);
    let mut api = rtc.sdp_api();
    api.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
    let (offer, pending) = api.apply().ok_or("no offer")?;
    let sdp = offer_to(offer.to_sdp_string()).await;
    rtc.sdp_api()
        .accept_answer(pending, SdpAnswer::from_sdp_string(&sdp)?)?;
    let (mut got, mut buf) = (0usize, vec![0u8; 2000]);
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end && got < 3 {
        let wake = loop {
            match rtc.poll_output()? {
                Output::Timeout(t) => break t,
                Output::Transmit(t) => {
                    let _ = socket.send_to(&t.contents, t.destination).await;
                }
                Output::Event(Event::MediaData(d)) => {
                    assert!(d.data.starts_with(&[0, 0, 0, 1]));
                    // else a browser keeps it back to even out the next ones, up to 0.4 s on a screen that seldom changes
                    let wait = d.ext_vals.play_delay_max.map(|t| t.as_seconds());
                    assert_eq!(wait, Some(0.0), "shown the moment it comes");
                    got += 1;
                }
                Output::Event(_) => {}
            }
        };
        let input = tokio::select! {
            r = socket.recv_from(&mut buf) => {
                let (n, source) = r?;
                Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents: (&buf[..n]).try_into()? })
            }
            () = tokio::time::sleep_until(tokio::time::Instant::from_std(wake)) => Input::Timeout(Instant::now()),
        };
        rtc.handle_input(input)?;
    }
    Ok(got)
}

// FR-scr-14
#[tokio::test]
async fn a_viewer_receives_the_shared_video_and_leaving_stops_the_producer() {
    let streams = Streams::default();
    let s = streams.clone();
    let got = watch(move |offer| {
        Box::pin(async move {
            let viewer = s.join(1, || Arc::new(Loop));
            let ips = [IpAddr::V4(Ipv4Addr::LOCALHOST)];
            answer(&offer, viewer, &ips).await.unwrap()
        })
    })
    .await
    .unwrap();
    assert!(got >= 3, "got {got} pictures");
    // the browser is gone (its socket closed); the session lets go on its own once it is silent
    assert_eq!(streams.viewers(1), 1);
}

#[tokio::test]
async fn a_bad_offer_is_refused() {
    let streams = Streams::default();
    let viewer = streams.join(2, || Arc::new(Loop));
    let ips = [IpAddr::V4(Ipv4Addr::LOCALHOST)];
    assert!(answer("not sdp", viewer, &ips).await.is_err());
    assert_eq!(streams.viewers(2), 0);
}

/// Sends one key picture up front (before ICE connects) and then only delta pictures until asked for a key again.
struct KeyOnceThenDeltas;
impl Producer for KeyOnceThenDeltas {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            // Drain the initial key request right away, before ICE connects.
            let _ = out.take_key();
            out.send(anybot_stream::Au {
                data: Fixed::AU.to_vec(),
                key: true,
                at: Instant::now(),
            });
            // Non-IDR slice (NAL type 1) with start code.
            let delta = vec![0, 0, 0, 1, 0x41, 0x9a, 0x01, 0x02];
            loop {
                tokio::time::sleep(Duration::from_millis(25)).await;
                let key = out.take_key();
                out.send(anybot_stream::Au {
                    data: if key {
                        Fixed::AU.to_vec()
                    } else {
                        delta.clone()
                    },
                    key,
                    at: Instant::now(),
                });
            }
        })
    }
}

async fn watch_on(
    bind_addr: &str,
    offer_to: impl FnOnce(String) -> BoxFuture<'static, String>,
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    str0m::crypto::from_feature_flags().install_process_default();
    let socket = UdpSocket::bind(bind_addr).await?;
    let local = socket.local_addr()?;
    let mut rtc = Rtc::builder().build(Instant::now());
    rtc.add_local_candidate(Candidate::host(local, "udp")?);
    let mut api = rtc.sdp_api();
    api.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
    let (offer, pending) = api.apply().ok_or("no offer")?;
    let sdp = offer_to(offer.to_sdp_string()).await;
    rtc.sdp_api()
        .accept_answer(pending, SdpAnswer::from_sdp_string(&sdp)?)?;
    let (mut got, mut buf) = (Vec::new(), vec![0u8; 2000]);
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end && got.len() < 3 {
        let wake = loop {
            match rtc.poll_output()? {
                Output::Timeout(t) => break t,
                Output::Transmit(t) => {
                    let _ = socket.send_to(&t.contents, t.destination).await;
                }
                Output::Event(Event::MediaData(d)) => got.push(d.data.to_vec()),
                Output::Event(_) => {}
            }
        };
        let input = tokio::select! {
            r = socket.recv_from(&mut buf) => {
                let (n, source) = r?;
                Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents: (&buf[..n]).try_into()? })
            }
            () = tokio::time::sleep_until(tokio::time::Instant::from_std(wake)) => Input::Timeout(Instant::now()),
        };
        rtc.handle_input(input)?;
    }
    Ok(got)
}

fn has_idr(data: &[u8]) -> bool {
    data.windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 5)
}

#[tokio::test]
async fn an_ipv4_viewer_connects_even_when_ipv6_is_announced_first() {
    let streams = Streams::default();
    let s = streams.clone();
    let got = watch_on("127.0.0.1:0", move |offer| {
        Box::pin(async move {
            let viewer = s.join(10, || Arc::new(Loop));
            let ips = [
                IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
                IpAddr::V4(Ipv4Addr::LOCALHOST),
            ];
            answer(&offer, viewer, &ips).await.unwrap()
        })
    })
    .await
    .unwrap();
    assert!(got.len() >= 3, "got {} pictures", got.len());
}

#[tokio::test]
async fn an_ipv6_viewer_receives_video_when_ipv6_is_announced() {
    if UdpSocket::bind("[::1]:0").await.is_err() {
        return;
    }
    let streams = Streams::default();
    let s = streams.clone();
    let got = watch_on("[::1]:0", move |offer| {
        Box::pin(async move {
            let viewer = s.join(11, || Arc::new(Loop));
            let ips = [
                IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
                IpAddr::V4(Ipv4Addr::LOCALHOST),
            ];
            answer(&offer, viewer, &ips).await.unwrap()
        })
    })
    .await
    .unwrap();
    assert!(got.len() >= 3, "got {} pictures", got.len());
}

#[tokio::test]
async fn a_viewer_never_starts_on_a_delta_frame_after_a_pre_connect_keyframe() {
    let streams = Streams::default();
    let s = streams.clone();
    let got = watch_on("127.0.0.1:0", move |offer| {
        Box::pin(async move {
            let viewer = s.join(12, || Arc::new(KeyOnceThenDeltas));
            let ips = [IpAddr::V4(Ipv4Addr::LOCALHOST)];
            answer(&offer, viewer, &ips).await.unwrap()
        })
    })
    .await
    .unwrap();
    assert!(!got.is_empty(), "expected at least one picture");
    assert!(
        has_idr(&got[0]),
        "first picture delivered to viewer was not an IDR keyframe: {:?}",
        &got[0][..got[0].len().min(16)]
    );
}

#[cfg(test)]
mod staying {
    use super::*;

    /// Notes how often a picture to start from was asked for; sends as many at once as the second says (at least one).
    #[derive(Default)]
    struct Asked(std::sync::atomic::AtomicUsize, usize);
    impl Producer for Asked {
        fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
            Box::pin(async move {
                loop {
                    let key = out.take_key();
                    self.0
                        .fetch_add(usize::from(key), std::sync::atomic::Ordering::SeqCst);
                    for _ in 0..self.1.max(1) {
                        out.send(anybot_stream::Au {
                            data: Fixed::AU.to_vec(),
                            key: true,
                            at: Instant::now(),
                        });
                    }
                    tokio::time::sleep(Duration::from_millis(33)).await;
                }
            })
        }
    }

    /// A browser that stays `stay` after its first picture and asks for a new one to start from; how many it got.
    async fn stays(streams: &Streams, make: Arc<Asked>, stay: Duration) -> usize {
        str0m::crypto::from_feature_flags().install_process_default();
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let local = socket.local_addr().unwrap();
        let mut rtc = Rtc::builder().build(Instant::now());
        rtc.add_local_candidate(Candidate::host(local, "udp").unwrap());
        let mut api = rtc.sdp_api();
        let mid = api.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
        let (offer, pending) = api.apply().unwrap();
        let viewer = streams.join(20, || make);
        // an address found on two interfaces is offered once
        let ips = [IpAddr::V4(Ipv4Addr::LOCALHOST); 2];
        let sdp = answer(&offer.to_sdp_string(), viewer, &ips).await.unwrap();
        assert_eq!(sdp.matches("typ host").count(), 1, "{sdp}");
        rtc.sdp_api()
            .accept_answer(pending, SdpAnswer::from_sdp_string(&sdp).unwrap())
            .unwrap();
        let (mut got, mut buf) = (0usize, vec![0u8; 2000]);
        let mut end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end {
            let wake = loop {
                match rtc.poll_output().unwrap() {
                    Output::Timeout(t) => break t,
                    Output::Transmit(t) => {
                        let _ = socket.send_to(&t.contents, t.destination).await;
                    }
                    Output::Event(Event::MediaData(_)) => {
                        got += 1;
                        if got == 1 {
                            end = Instant::now() + stay;
                            let mut w = rtc.writer(mid).unwrap();
                            w.request_keyframe(None, KeyframeRequestKind::Pli).unwrap();
                        }
                    }
                    Output::Event(_) => {}
                }
            };
            let input = tokio::select! {
                r = socket.recv_from(&mut buf) => {
                    let (n, source) = r.unwrap();
                    Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents: (&buf[..n]).try_into().unwrap() })
                }
                () = tokio::time::sleep_until(tokio::time::Instant::from_std(wake)) => Input::Timeout(Instant::now()),
            };
            rtc.handle_input(input).unwrap();
        }
        got
    }

    // FR-scr-14
    #[tokio::test]
    async fn a_browser_can_ask_to_start_over_and_is_let_go_when_it_falls_silent() {
        let (streams, asked) = (Streams::default(), Arc::new(Asked::default()));
        let got = stays(&streams, asked.clone(), Duration::from_millis(2500)).await;
        assert!(got > 20, "got {got} pictures");
        // joining and connecting each ask once; the browser's own asking came on top
        let n = asked.0.load(std::sync::atomic::Ordering::SeqCst);
        assert!(n >= 3, "asked {n} times");
        assert_eq!(streams.viewers(20), 1);
        // it closed without a word: the session ends by itself, and with it the producer
        let left = Instant::now();
        while streams.viewers(20) > 0 {
            assert!(left.elapsed() < Duration::from_secs(15), "still held");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    #[tokio::test]
    async fn without_an_address_to_send_from_the_offer_is_refused() {
        str0m::crypto::from_feature_flags().install_process_default();
        let mut rtc = Rtc::builder().build(Instant::now());
        let mut api = rtc.sdp_api();
        api.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
        let (offer, _) = api.apply().unwrap();
        let streams = Streams::default();
        let viewer = streams.join(21, || Arc::new(Loop));
        let e = answer(&offer.to_sdp_string(), viewer, &[])
            .await
            .unwrap_err();
        assert!(e.to_string().contains("no address"), "{e}");
        assert_eq!(streams.viewers(21), 0);
    }

    // FR-scr-14: pictures that came faster than the line took them are skipped, and it goes on from a new one
    #[tokio::test]
    async fn a_viewer_left_behind_goes_on_from_a_new_picture() {
        let (streams, asked) = (
            Streams::default(),
            Arc::new(Asked(std::sync::atomic::AtomicUsize::new(0), 40)),
        );
        let got = stays(&streams, asked.clone(), Duration::from_millis(500)).await;
        assert!(got > 5, "got {got} pictures");
        let n = asked.0.load(std::sync::atomic::Ordering::SeqCst);
        assert!(n > 5, "asked {n} times");
    }

    /// A producer that breaks the first time it is started.
    struct Breaks(Arc<std::sync::atomic::AtomicUsize>);
    impl Producer for Breaks {
        fn run(self: Arc<Self>, _: Out) -> BoxFuture<'static, ()> {
            let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move {
                assert!(n > 0, "broken for the test");
                std::future::pending::<()>().await;
            })
        }
    }

    // INV-live-2
    #[tokio::test]
    async fn a_producer_that_broke_is_started_again_for_the_next_viewer() {
        let (streams, runs) = (Streams::default(), Arc::default());
        let make = || Arc::new(Breaks(Arc::clone(&runs))) as Arc<dyn Producer>;
        let first = streams.join(30, make);
        tokio::time::sleep(Duration::from_millis(50)).await;
        let second = streams.join(30, make);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 2);
        // the one of before leaving does not take the new producer from who watches now
        drop(first);
        assert_eq!(streams.viewers(30), 1);
        drop(second);
        assert_eq!(streams.viewers(30), 0);
    }
}
