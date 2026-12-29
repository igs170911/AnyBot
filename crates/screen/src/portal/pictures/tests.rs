//! Reading pictures from a program, with small shell programs in the place of GStreamer: a screen of 2×2 pixels.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

const SIZE: (u32, u32) = (2, 2);
const SOON: Duration = Duration::from_millis(50);
const LONG: Duration = Duration::from_secs(5);

/// The pictures `script` writes, how often it was started, and the file it may write its process number to.
fn pictures(name: &str, script: &str, idle: Duration) -> (Pictures, Arc<AtomicUsize>, PathBuf) {
    let dir = anybot_store::scratch::path("screen-tests", name);
    std::fs::create_dir_all(&dir).unwrap();
    let pid = dir.join("pid");
    let started = Arc::new(AtomicUsize::new(0));
    let (n, script, at) = (started.clone(), script.to_owned(), pid.clone());
    let make: Make = Box::new(move |_| {
        n.fetch_add(1, Ordering::SeqCst);
        let mut c = Command::new("sh");
        c.args(["-c", &script, "sh"]).arg(&at);
        c
    });
    (Pictures::by(make, idle, LONG), started, pid)
}

/// One picture of the byte `b`.
fn picture(b: char) -> String {
    format!("printf '{}';", b.to_string().repeat(16))
}

fn until(what: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < LONG {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn runs(pid: &Path) -> bool {
    std::fs::read_to_string(pid)
        .is_ok_and(|p| Path::new("/proc").join(p.trim()).join("fd").is_dir())
}

// INV-live-12
#[test]
fn one_program_gives_every_picture_and_a_still_screen_gives_none() {
    let script = format!("{} exec sleep 30", picture('a'));
    let (p, started, _) = pictures("pictures-still", &script, LONG);
    let first = p.look(SIZE, SOON).unwrap().unwrap();
    assert_eq!((first.w, first.h, first.stride), (2, 2, 8));
    assert!(first.blue_first && first.px.iter().all(|b| *b == b'a'));
    for _ in 0..5 {
        assert_eq!(p.look(SIZE, Duration::from_millis(5)).unwrap(), None);
    }
    // whoever wants the screen of now gets it, changed or not
    assert_eq!(p.look(SIZE, Duration::ZERO).unwrap(), Some(first.clone()));
    assert_eq!(p.latest(SIZE).unwrap(), first);
    assert_eq!(started.load(Ordering::SeqCst), 1);
}

#[test]
fn a_look_waits_for_the_screen_to_change_and_a_bots_own_look_takes_no_change_from_it() {
    let script = format!("{} sleep 0.4; {} exec sleep 30", picture('a'), picture('b'));
    let (p, _, _) = pictures("pictures-change", &script, LONG);
    assert!(p.look(SIZE, SOON).unwrap().is_some());
    assert!(until(|| p.latest(SIZE).unwrap().px[0] == b'b'));
    let changed = p.look(SIZE, LONG).unwrap().unwrap();
    assert_eq!(changed.px[0], b'b');
}

// INV-live-1
#[test]
fn a_stream_that_ended_is_gone_and_its_last_picture_is_not_given_again() {
    let (p, started, _) = pictures("pictures-ended", &picture('a'), LONG);
    assert!(until(|| matches!(
        p.look(SIZE, Duration::ZERO),
        Err(Error::Gone(_))
    )));
    assert!(matches!(p.latest(SIZE), Err(Error::Gone(_))));
    assert_eq!(started.load(Ordering::SeqCst), 1);
}

// INV-live-4
#[test]
fn a_stream_that_ended_while_nobody_looked_is_gone_too() {
    let script = format!(
        "[ -e \"$1\" ] && exit 1; echo $$ > \"$1\"; {} exec sleep 30",
        picture('a')
    );
    let (p, started, pid) = pictures("pictures-unseen", &script, Duration::from_millis(200));
    assert!(p.look(SIZE, SOON).unwrap().is_some());
    assert!(until(|| !runs(&pid)));
    // the next run finds no stream: the one there was is no more
    assert!(matches!(p.look(SIZE, SOON), Err(Error::Gone(_))));
    assert!(matches!(p.look(SIZE, SOON), Err(Error::Gone(_))));
    assert_eq!(started.load(Ordering::SeqCst), 2);
}

#[test]
fn a_program_that_gives_nothing_is_not_started_over_and_over() {
    let (p, started, _) = pictures("pictures-none", "exit 1", LONG);
    for _ in 0..5 {
        assert!(matches!(p.look(SIZE, SOON), Err(Error::Failed(_))));
    }
    assert_eq!(started.load(Ordering::SeqCst), 1);
    let absent: Make = Box::new(|_| Command::new("/nowhere/no-such-program"));
    let p = Pictures::by(absent, LONG, LONG);
    assert!(matches!(p.latest(SIZE), Err(Error::Failed(_))));
}

// INV-live-12
#[test]
fn the_program_ends_when_nobody_looks_and_starts_again_when_somebody_does() {
    let script = format!("echo $$ > \"$1\"; {} exec sleep 30", picture('a'));
    let (p, started, pid) = pictures("pictures-idle", &script, Duration::from_millis(300));
    assert!(p.look(SIZE, SOON).unwrap().is_some());
    assert!(runs(&pid));
    assert!(until(|| !runs(&pid)), "still running");
    // a new run's first picture is news to the live view
    assert!(p.look(SIZE, SOON).unwrap().is_some());
    assert_eq!(started.load(Ordering::SeqCst), 2);
    assert!(until(|| runs(&pid)));
    drop(p);
    assert!(until(|| !runs(&pid)), "outlives the desktop's session");
}

#[test]
fn a_screen_of_another_size_is_read_anew() {
    let script = format!("{} {} exec sleep 30", picture('a'), picture('a'));
    let (p, started, _) = pictures("pictures-size", &script, LONG);
    assert_eq!(p.latest(SIZE).unwrap().px.len(), 16);
    assert_eq!(p.latest((4, 2)).unwrap().px.len(), 32);
    assert_eq!(started.load(Ordering::SeqCst), 2);
}

#[test]
fn the_stream_is_read_in_the_screens_size_and_the_reader_ends_with_it() {
    let cmd = reader(109, (1920, 1080));
    let args: Vec<_> = cmd.get_args().filter_map(|a| a.to_str()).collect();
    assert!(args.contains(&"path=109") && args.contains(&"on-disconnect=error"));
    assert!(args.contains(&"video/x-raw,format=BGRx,width=1920,height=1080"));
}
