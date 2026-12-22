//! Cisco's real encoder, downloaded from Cisco (needs the network): `cargo test -p anybot-stream --test real_encoder -- --ignored`.

use anybot_stream::{CiscoMaker, I420, Make, Provision, RATES};

#[tokio::test]
#[ignore = "downloads Cisco's library; run by hand with --ignored"]
async fn the_pinned_library_downloads_loads_and_encodes_a_key_picture() {
    let tools =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/stream-tools");
    let lib = Provision::new(tools).ensure().await.unwrap();
    let mut enc = CiscoMaker::new(lib).make(&RATES[1]).unwrap();
    let pic = I420::new(320, 180);
    let au = enc.encode(&pic, true).unwrap();
    assert!(au.starts_with(&[0, 0, 0, 1]) && au.len() > 20);
}
