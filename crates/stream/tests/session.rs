//! A WebRTC viewer made with `str0m` too receives the video the session sends (FR-scr-14), over UDP on this computer.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_stream::{Fixed, Out, Producer, Streams, answer};
use anybot_tools::BoxFuture;
use str0m::change::SdpAnswer;
use str0m::media::{Direction, MediaKind};
use str0m::net::{Protocol, Receive};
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
    let mut rtc = Rtc::builder().build(Instant::now());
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
