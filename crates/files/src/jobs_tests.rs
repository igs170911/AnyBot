//! Tests of the book of running commands: output buffers, background limits, stopping and forgetting.

use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{Guard, Job, Jobs, KEEP_FINISHED, MAX_LIVE, OutBuf, Screen, lock};
use crate::tests::rig::alive;

/// A job that only has an exit channel (no process).
fn job(id: u32, bot: i64) -> (Arc<Job>, watch::Sender<Option<i32>>) {
    let (tx, rx) = watch::channel(None);
    let j = Job::new(
        id,
        bot,
        format!("cmd {id}"),
        Screen::Pipe(OutBuf::default()),
        0,
        rx,
    );
    (Arc::new(j), tx)
}

/// A real `sleep` in its own process group, as a command is started.
fn sleeper(id: u32, bot: i64) -> (Arc<Job>, watch::Sender<Option<i32>>, std::process::Child) {
    use std::os::unix::process::CommandExt;
    let child = std::process::Command::new("sleep")
        .arg("300")
        .process_group(0)
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let pgid = i32::try_from(child.id()).unwrap();
    let (tx, rx) = watch::channel(None);
    let j = Job::new(
        id,
        bot,
        "sleep 300".into(),
        Screen::Pipe(OutBuf::default()),
        pgid,
        rx,
    );
    (Arc::new(j), tx, child)
}

async fn dies(mut child: std::process::Child) {
    for _ in 0..200 {
        if child.try_wait().unwrap().is_some() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the process is still alive");
}

#[test]
fn the_buffer_keeps_what_is_pushed_in_order() {
    let b = OutBuf::default();
    b.push("one ");
    b.push("two");
    assert_eq!(b.snapshot(), "one two");
}

// FR-files-10
#[test]
fn a_huge_output_keeps_only_its_newest_part_cut_at_a_character() {
    let b = OutBuf::default();
    b.push(&"a".repeat(MAX_LIVE));
    b.push("é-end");
    let s = b.snapshot();
    assert!(s.len() <= MAX_LIVE, "{}", s.len());
    assert!(s.ends_with("é-end"));
    // cutting inside the two bytes of é must not leave half of it
    let b = OutBuf::default();
    b.push("é");
    b.push(&"b".repeat(MAX_LIVE - 1));
    let s = b.snapshot();
    assert!(
        s.is_char_boundary(0) && s.chars().all(|c| c == 'b'),
        "{}",
        s.len()
    );
}

#[test]
fn a_job_shows_its_output_and_none_of_its_state_before_it_ends() {
    let (j, _tx) = job(1, 5);
    if let Screen::Pipe(b) = &j.screen {
        b.push("hello");
    }
    assert_eq!(j.text(), "hello");
    assert_eq!(j.exit_code(), None);
    assert!(!j.is_background());
    assert_eq!(j.pgid(), 0);
}

#[test]
fn the_first_stopper_is_remembered() {
    let (j, _tx) = job(1, 5);
    assert_eq!(j.stopped_by(), None);
    j.mark_stopped("bot");
    j.mark_stopped("user");
    assert_eq!(j.stopped_by(), Some("bot"));
}

#[test]
fn ids_count_up_for_each_bot_on_its_own() {
    let jobs = Jobs::default();
    assert_eq!(jobs.next_id(1), 1);
    assert_eq!(jobs.next_id(1), 2);
    assert_eq!(jobs.next_id(2), 1);
}

#[test]
fn only_background_jobs_of_the_bot_are_found_and_listed_oldest_first() {
    let jobs = Jobs::default();
    let (a, _ta) = job(1, 5);
    let (b, _tb) = job(2, 5);
    let (c, _tc) = job(1, 6);
    for j in [&a, &b, &c] {
        jobs.add(j.clone());
    }
    assert!(
        jobs.get(5, 1).is_none(),
        "a foreground job is not asked about"
    );
    jobs.move_to_background(&b);
    jobs.move_to_background(&a);
    jobs.move_to_background(&c);
    assert_eq!(jobs.get(5, 2).unwrap().id, 2);
    assert!(jobs.get(6, 2).is_none());
    let ids: Vec<u32> = jobs.list(5).iter().map(|j| j.id).collect();
    assert_eq!(ids, vec![1, 2]);
}

#[test]
fn a_job_can_be_removed_and_others_stay() {
    let jobs = Jobs::default();
    let (a, _ta) = job(1, 5);
    let (b, _tb) = job(2, 5);
    jobs.add(a.clone());
    jobs.add(b.clone());
    jobs.move_to_background(&a);
    jobs.move_to_background(&b);
    jobs.remove(&a);
    assert!(jobs.get(5, 1).is_none());
    assert!(jobs.get(5, 2).is_some());
}

#[test]
fn running_in_the_background_counts_only_unfinished_jobs() {
    let jobs = Jobs::default();
    let (a, _ta) = job(1, 5);
    let (b, tb) = job(2, 5);
    for j in [&a, &b] {
        jobs.add(j.clone());
        jobs.move_to_background(j);
    }
    assert_eq!(jobs.running_in_background(5), 2);
    tb.send_replace(Some(0));
    assert_eq!(jobs.running_in_background(5), 1);
    assert_eq!(jobs.running_in_background(9), 0);
}

// FR-files-13
#[test]
fn a_finished_job_is_forgotten_after_the_keep_time() {
    let jobs = Jobs::default();
    let (a, ta) = job(1, 5);
    jobs.add(a.clone());
    jobs.move_to_background(&a);
    ta.send_replace(Some(0));
    assert!(
        jobs.get(5, 1).is_some(),
        "still asked about just after it ended"
    );
    let long_ago = Instant::now().checked_sub(KEEP_FINISHED + Duration::from_secs(5));
    *lock(&a.finished) = long_ago;
    assert!(jobs.get(5, 1).is_none());
    assert!(jobs.list(5).is_empty());
}

// FR-files-13
#[test]
fn moving_a_finished_job_to_the_background_starts_its_keep_time() {
    let jobs = Jobs::default();
    let (a, ta) = job(1, 5);
    ta.send_replace(Some(0));
    jobs.move_to_background(&a);
    assert!(lock(&a.finished).is_some());
}

#[test]
fn finishing_is_noted_once() {
    let (a, _t) = job(1, 5);
    a.mark_finished();
    let first = *lock(&a.finished);
    a.mark_finished();
    assert_eq!(*lock(&a.finished), first);
}

#[tokio::test]
async fn waiting_for_the_end_says_whether_it_came_in_time() {
    let (a, ta) = job(1, 5);
    assert!(!a.wait_end(Duration::from_millis(30)).await);
    ta.send_replace(Some(2));
    assert!(a.wait_end(Duration::from_secs(5)).await);
    assert_eq!(a.exit_code(), Some(2));
}

// FR-files-4
#[tokio::test]
async fn killing_a_job_ends_its_process_group() {
    let (j, _tx, child) = sleeper(1, 5);
    j.kill();
    dies(child).await;
}

#[test]
fn a_job_without_a_process_group_is_not_killed() {
    // group 0 means "my own group": without the guard this very test run is killed here
    let (j, _tx) = job(1, 5);
    assert_eq!(j.pgid(), 0);
    j.kill();
}

#[tokio::test]
async fn stop_all_ends_the_running_background_jobs_of_one_bot_and_says_who() {
    let jobs = Jobs::default();
    let (mine, _t1, c1) = sleeper(1, 5);
    let (other, _t2, c2) = sleeper(1, 6);
    let (done, td) = job(2, 5);
    for j in [&mine, &other, &done] {
        jobs.add(j.clone());
        jobs.move_to_background(j);
    }
    td.send_replace(Some(0));
    assert_eq!(jobs.stop_all(5), 1);
    assert_eq!(mine.stopped_by(), Some("user"));
    assert_eq!(done.stopped_by(), None);
    dies(c1).await;
    assert!(alive(i32::try_from(c2.id()).unwrap()));
    other.kill();
    dies(c2).await;
}

#[tokio::test]
async fn stopping_terminals_leaves_pipe_commands_running() {
    let jobs = Jobs::default();
    let (p, _t, child) = sleeper(1, 5);
    jobs.add(p.clone());
    jobs.move_to_background(&p);
    jobs.stop_terminals(5);
    assert_eq!(p.stopped_by(), None);
    assert!(alive(i32::try_from(child.id()).unwrap()));
    p.kill();
    dies(child).await;
}

#[tokio::test]
async fn an_armed_guard_ends_and_forgets_the_command_when_dropped() {
    let jobs = Arc::new(Jobs::default());
    let (j, _tx, child) = sleeper(1, 5);
    jobs.add(j.clone());
    jobs.move_to_background(&j);
    drop(Guard::new(j.clone(), jobs.clone()));
    dies(child).await;
    assert!(jobs.get(5, 1).is_none());
}

#[tokio::test]
async fn a_disarmed_guard_leaves_the_command_alone() {
    let jobs = Arc::new(Jobs::default());
    let (j, _tx, child) = sleeper(1, 5);
    jobs.add(j.clone());
    jobs.move_to_background(&j);
    let mut g = Guard::new(j.clone(), jobs.clone());
    g.disarm();
    drop(g);
    assert!(jobs.get(5, 1).is_some());
    assert!(alive(i32::try_from(child.id()).unwrap()));
    j.kill();
    dies(child).await;
}

#[tokio::test]
async fn dropping_the_book_kills_what_still_runs() {
    let jobs = Jobs::default();
    let (j, _tx, child) = sleeper(1, 5);
    jobs.add(j);
    drop(jobs);
    dies(child).await;
}
