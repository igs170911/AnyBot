//! The H.264 encoder: Cisco's OpenH264 loaded from the pinned file, behind a trait so the rest runs
//! (and is tested) without it.

use std::path::Path;
use std::time::Instant;

use openh264::encoder::{
    BitRate, Encoder as Cisco, EncoderConfig, FrameRate, RateControlMode, UsageType, VuiConfig,
};
use openh264::formats::YUVSource;
use openh264::{OpenH264API, Timestamp};

use crate::Error;
use crate::rate::Rate;
use crate::yuv::I420;

impl YUVSource for I420 {
    fn dimensions(&self) -> (usize, usize) {
        (self.w, self.h)
    }
    fn strides(&self) -> (usize, usize, usize) {
        (self.w, self.w / 2, self.w / 2)
    }
    fn y(&self) -> &[u8] {
        &self.y
    }
    fn u(&self) -> &[u8] {
        &self.u
    }
    fn v(&self) -> &[u8] {
        &self.v
    }
}

/// Turns pictures into H.264 access units (Annex B, each with its start codes).
pub trait Encoder: Send {
    /// The access unit of `pic`; an IDR (a picture a viewer can start from) when `key`.
    /// Empty when the encoder skipped the picture.
    fn encode(&mut self, pic: &I420, key: bool) -> Result<Vec<u8>, Error>;
}

/// Makes an encoder for the bits and pictures a second of a rate (its pictures are all of one size).
pub trait Make: Send + Sync {
    fn make(&self, rate: &Rate) -> Result<Box<dyn Encoder>, Error>;
}

/// Cisco's encoder, and when it started (the bit rate is kept by the time between pictures).
pub struct H264(Cisco, Instant);

impl H264 {
    /// Load the library at `lib` (it must be Cisco's build: the crate compares it with Cisco's checksums).
    pub fn open(lib: &Path, rate: &Rate) -> Result<Self, Error> {
        let api =
            OpenH264API::from_blob_path(lib).map_err(|e| Error::NotReady { why: e.to_string() })?;
        let cfg = EncoderConfig::new()
            .usage_type(UsageType::ScreenContentRealTime)
            .rate_control_mode(RateControlMode::Bitrate)
            .bitrate(BitRate::from_bps(rate.kbps * 1000))
            .max_frame_rate(FrameRate::from_hz(rate.fps as f32))
            // screen content does not support these two (Cisco turns them off and says so on every start)
            .adaptive_quantization(false)
            .background_detection(false)
            // the bit rate only holds when the encoder may drop a picture; a dropped one comes back empty
            .skip_frames(true)
            // what `yuv` makes: without saying so a browser guesses, and shows the colours a little wrong
            .vui(VuiConfig::bt709());
        Cisco::with_api_config(api, cfg)
            .map(|e| Self(e, Instant::now()))
            .map_err(|e| Error::Encode(e.to_string()))
    }
}

impl Encoder for H264 {
    fn encode(&mut self, pic: &I420, key: bool) -> Result<Vec<u8>, Error> {
        if key {
            self.0.force_intra_frame();
        }
        let at = self.1.elapsed().as_millis() as u64;
        self.0
            .encode_at(pic, Timestamp::from_millis(at))
            .map(|bits| bits.to_vec())
            .map_err(|e| Error::Encode(e.to_string()))
    }
}

/// Makes Cisco encoders from one loaded library file.
pub struct CiscoMaker {
    lib: std::path::PathBuf,
}

impl CiscoMaker {
    pub fn new(lib: std::path::PathBuf) -> Self {
        Self { lib }
    }
}

impl Make for CiscoMaker {
    fn make(&self, rate: &Rate) -> Result<Box<dyn Encoder>, Error> {
        H264::open(&self.lib, rate).map(|e| Box::new(e) as Box<dyn Encoder>)
    }
}

/// An encoder that needs nothing downloaded: every picture is the same small recorded IDR, so a page
/// has something to play (for the tests; the picture does not show the screen).
#[cfg(any(test, feature = "test-support"))]
pub struct Fixed;

#[cfg(any(test, feature = "test-support"))]
impl Fixed {
    /// One recorded access unit: SPS, PPS and an IDR slice of a 320×180 picture.
    pub const AU: &'static [u8] = include_bytes!("fixed.h264");
}

#[cfg(any(test, feature = "test-support"))]
impl Encoder for Fixed {
    fn encode(&mut self, _pic: &I420, _key: bool) -> Result<Vec<u8>, Error> {
        Ok(Self::AU.to_vec())
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Make for Fixed {
    fn make(&self, _: &Rate) -> Result<Box<dyn Encoder>, Error> {
        Ok(Box::new(Self))
    }
}
