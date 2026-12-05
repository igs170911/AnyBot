//! The screen of THIS computer, for real (#478.5; also the only test of wlr.rs, x11.rs and desktop.rs against a real desktop): the pinned driver is downloaded and checked,
//! LibreOffice Writer is opened, something is typed and saved, and the file is read back.
//! It moves the real mouse and types on the real keyboard, so it is `#[ignore]`d. Run it by hand
//! from a terminal of the desktop, with nobody touching the mouse:
//!
//! `cargo test -p anybot-screen --test real_screen -- --ignored --nocapture`
//!
//! Screenshots go to `target/screens/real-screen/`; the data folder is `target/real-screen-data/`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anybot_screen::{Act, Backend, Cua, Provision, Shot, Status, opener, pinned};
use serde_json::json;

fn target() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../")
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target")
}

fn save(shot: &Shot, name: &str) {
    let dir = here().join("screens/real-screen");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(name), shot.frame.to_png());
}

async fn wait_front(b: &dyn Backend, program: &str, secs: u64) -> Shot {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Ok(s) = b.shot().await
            && s.front.program.contains(program)
        {
            return s;
        }
        assert!(Instant::now() < end, "{program} did not come to the front");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Ends the program this test opened (by its process number), whatever happens to the test.
struct Close(Option<i64>);

impl Drop for Close {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _ = std::process::Command::new("kill")
                .arg(pid.to_string())
                .status();
        }
    }
}

async fn step(b: &dyn Backend, act: Act, what: &str) {
    let t = Instant::now();
    let r = b.act(act).await;
    let ws = std::process::Command::new("hyprctl")
        .args(["-j", "activeworkspace"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .find(|l| l.contains("\"id\""))
                .unwrap_or("")
                .trim()
                .to_owned()
        })
        .unwrap_or_default();
    eprintln!(
        "{what}: {:?} ({} ms) {ws}",
        r.is_ok(),
        t.elapsed().as_millis()
    );
    assert!(r.is_ok(), "{what}: {r:?}");
    tokio::time::sleep(Duration::from_millis(1500)).await;
}

/// Open Writer the way the screen tool does (a profile of its own keeps the user's settings out of it).
async fn open_writer(backend: &dyn Backend, exe: PathBuf) -> (Shot, Close) {
    let profile = target().join("spike-cua/lo-profile");
    let arg = format!("-env:UserInstallation=file://{}", profile.display());
    let cua = Cua::new(exe);
    let launched = cua
        .call(
            "launch_app",
            json!({"name": "soffice", "additional_arguments": [arg, "--writer", "--norestore", "--nologo"]}),
        )
        .await;
    let pid = launched
        .ok()
        .and_then(|o| o.data.get("pid").and_then(serde_json::Value::as_i64));
    eprintln!("writer pid: {pid:?}");
    let close = Close(pid);
    let shot = wait_front(backend, "libreoffice-writer", 60).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let shot = backend.shot().await.unwrap_or(shot);
    save(&shot, "1-opened.png");
    eprintln!("front: {:?}, {} elements", shot.front, shot.elements.len());
    (shot, close)
}

/// The `content.xml` of an .odt file.
fn content_of(file: &Path) -> String {
    let bytes = std::fs::read(file).unwrap_or_default();
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap_or_else(|e| unreachable!("{e}"));
    let mut xml = String::new();
    let mut entry = zip
        .by_name("content.xml")
        .unwrap_or_else(|e| unreachable!("{e}"));
    std::io::Read::read_to_string(&mut entry, &mut xml).unwrap_or_default();
    xml
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn writer_is_opened_typed_into_saved_and_read_back() {
    eprintln!("接下來會動到滑鼠和鍵盤");
    let data = here().join("real-screen-data");
    let _ = std::fs::create_dir_all(&data);
    let file = data.join("hello.odt");
    let _ = std::fs::remove_file(&file);

    let t = Instant::now();
    let exe = Provision::new(data.join("tools"), None, pinned())
        .ensure()
        .await;
    eprintln!("driver: {exe:?} ({} ms)", t.elapsed().as_millis());
    let exe = exe.unwrap_or_else(|e| unreachable!("{e:?}"));
    let backend = opener()(exe.clone()).unwrap_or_else(|e| unreachable!("{e:?}"));
    assert_eq!(backend.status().await, Status::Ready);

    let (shot, _close) = open_writer(backend.as_ref(), exe).await;
    let body = shot
        .elements
        .iter()
        .find(|e| e.role.contains("text") || e.role.contains("paragraph"));
    let at = body.map_or((shot.frame.w as i32 / 2, shot.frame.h as i32 / 2), |e| {
        e.rect.center()
    });
    let click = Act::Click {
        at,
        element: None,
        right: false,
        double: false,
        mods: vec![],
    };
    step(backend.as_ref(), click, "click the page").await;
    let text = "AnyBot real screen 123 \u{4e2d}\u{6587} ok";
    step(
        backend.as_ref(),
        Act::Type {
            text: text.into(),
            into: None,
            replace: false,
        },
        "type",
    )
    .await;
    if let Ok(s) = backend.shot().await {
        save(&s, "2-typed.png");
    }
    step(
        backend.as_ref(),
        Act::Key {
            combo: "ctrl+s".into(),
        },
        "save",
    )
    .await;
    if let Ok(s) = backend.shot().await {
        save(&s, "3-save-dialog.png");
    }
    step(
        backend.as_ref(),
        Act::Type {
            text: file.display().to_string(),
            into: None,
            replace: false,
        },
        "file name",
    )
    .await;
    step(
        backend.as_ref(),
        Act::Key {
            combo: "Return".into(),
        },
        "confirm",
    )
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    if let Ok(s) = backend.shot().await {
        save(&s, "4-saved.png");
    }

    let xml = content_of(&file);
    assert!(xml.contains(text), "the file does not hold the text: {xml}");
}
