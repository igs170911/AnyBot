//! A fake screen, a Bot, and the tool wired together; gates that record or refuse.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_screen::Screen;
use anybot_screen::test_support::FakeScreen;
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, PermitCheck, Tool, ToolOutput, Verdict};
use serde_json::{Value, json};

/// A gate that lets everything through and remembers what it was asked.
#[derive(Default)]
pub struct Judge {
    pub asked: Mutex<Vec<GateCall>>,
    pub deny: Mutex<Option<String>>,
}

impl Judge {
    pub fn args(&self) -> Vec<Value> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.iter().map(|c| c.args.clone()).collect()
    }
}

impl Gate for Judge {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(call.clone());
            match self
                .deny
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
            {
                Some(why) => Verdict::Deny(why),
                None => Verdict::Allow(Permit::unchecked()),
            }
        })
    }
}

pub struct World {
    pub fake: FakeScreen,
    pub screen: Screen,
    pub setup: Setup,
    pub judge: Arc<Judge>,
    tool: Arc<dyn Tool>,
}

pub async fn world(name: &str) -> World {
    let fake = FakeScreen::demo();
    let judge = Arc::new(Judge::default());
    let screen = Screen::new(Arc::new(fake.clone()), judge.clone()).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    World {
        fake,
        screen,
        setup: setup(name, 0).await,
        judge,
        tool,
    }
}

/// A world whose gate lets everything through without recording.
pub async fn open_world(name: &str) -> World {
    let mut w = world(name).await;
    w.screen =
        Screen::new(Arc::new(w.fake.clone()), Arc::new(AllowAll)).with_settle(Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    w.tool = w.screen.tools(&check).remove(0);
    w
}

impl World {
    /// Give the tool the pace of a real screen, `settle` between two looks.
    pub fn pace(&mut self, settle: Duration) {
        self.screen =
            Screen::new(Arc::new(self.fake.clone()), Arc::new(AllowAll)).with_settle(settle);
        let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
        self.tool = self.screen.tools(&check).remove(0);
    }

    pub async fn call(&self, args: Value) -> ToolOutput {
        let (ctx, _stop) = self.setup.ctx("c1");
        self.tool.run(args, ctx).await
    }

    /// A call written live: `feed` hands over its steps (and may press stop) while the tool is already working.
    pub async fn call_live<F, Fut>(&self, args: Value, feed: F) -> ToolOutput
    where
        F: FnOnce(anybot_tools::ItemSender, tokio::sync::watch::Sender<bool>) -> Fut,
        Fut: std::future::Future<Output = ()>,
    {
        let (mut ctx, stop) = self.setup.ctx("c1");
        let (tx, items) = anybot_tools::items_channel();
        ctx.more = Some(items);
        let (out, ()) = tokio::join!(self.tool.run(args, ctx), feed(tx, stop));
        out
    }

    /// The tool as the Bot gets it.
    pub fn tool(&self) -> &Arc<dyn Tool> {
        &self.tool
    }

    /// Wait until the screen has been acted on `n` times.
    pub async fn wait_acts(&self, n: usize) {
        for _ in 0..500 {
            if self.fake.acts().len() >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// The same, for a model that sees pictures (#697).
    pub async fn call_seeing(&self, args: Value) -> ToolOutput {
        let (mut ctx, _stop) = self.setup.ctx("c1");
        ctx.sees = true;
        self.tool.run(args, ctx).await
    }

    /// The same, as thread `thread` of Bot `bot`.
    pub async fn call_as(&self, bot: i64, thread: i64, args: Value) -> ToolOutput {
        let other = Setup {
            db: self.setup.db.clone(),
            bot,
            thread,
        };
        let (ctx, _stop) = other.ctx("c2");
        self.tool.run(args, ctx).await
    }

    pub async fn shot(&self) -> ToolOutput {
        self.call(json!({"action": "screenshot"})).await
    }
}

/// Width, height and RGBA pixels of a picture this crate wrote: a PNG
/// (filter 0, RGBA 8 bit) or a JPEG (the smaller of the two is stored).
pub fn decode(png: &[u8]) -> (usize, usize, Vec<u8>) {
    use std::io::Read;
    if png.starts_with(&[0xff, 0xd8]) {
        let opts = zune_jpeg::zune_core::options::DecoderOptions::default()
            .jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::RGBA);
        let mut dec = zune_jpeg::JpegDecoder::new_with_options(
            zune_jpeg::zune_core::bytestream::ZCursor::new(png),
            opts,
        );
        let px = dec.decode().unwrap_or_default();
        let (w, h) = dec.dimensions().unwrap_or_default();
        return (w, h, px);
    }
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
    let (w, h) = (be(16), be(20));
    let mut at = 8;
    let mut idat = Vec::new();
    while at + 8 <= png.len() {
        let len = be(at);
        if &png[at + 4..at + 8] == b"IDAT" {
            idat.extend_from_slice(&png[at + 8..at + 8 + len]);
        }
        at += 12 + len;
    }
    let mut raw = Vec::new();
    assert!(
        flate2::read::ZlibDecoder::new(&idat[..])
            .read_to_end(&mut raw)
            .is_ok()
    );
    let mut px = Vec::new();
    for row in raw.chunks(w * 4 + 1) {
        px.extend_from_slice(&row[1..]);
    }
    (w, h, px)
}

/// The file a result points at, as bytes.
pub async fn file_of(w: &World, out: &ToolOutput) -> Vec<u8> {
    let id = out
        .detail
        .as_ref()
        .and_then(|d| d["file"]["id"].as_str())
        .unwrap_or_default()
        .to_owned();
    let row = w.setup.db.get_file(&id).await.ok().flatten();
    let path = row.map(|r| w.setup.db.file_path(&r)).unwrap_or_default();
    std::fs::read(path).unwrap_or_default()
}

/// The number the result gives the element whose text is `name`.
pub fn num(text: &str, name: &str) -> u64 {
    let tag = format!("「{name}」");
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('[')
            && line.contains(&tag)
            && let Some((n, _)) = rest.split_once(']')
        {
            return n.parse().unwrap_or(0);
        }
    }
    0
}
