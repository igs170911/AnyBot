//! Commands end with AnyBot (NFR-files-5): a parent like AnyBot is killed
//! with SIGKILL and the watchdog (this very binary) ends the command's whole
//! group; and the groups a crash left behind are ended at the next start.
//! Only processes this test starts are touched.

#[cfg(test)]
mod real {
    #[cfg(target_os = "linux")]
    mod linux {
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        use std::os::unix::process::CommandExt;

        const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

        /// The live (not zombie) processes whose group is `pgid`.
        fn members(pgid: u32) -> Vec<u32> {
            let mut out = Vec::new();
            for e in std::fs::read_dir("/proc").unwrap().flatten() {
                let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                    continue;
                };
                let f: Vec<&str> = stat
                    .rsplit_once(')')
                    .unwrap()
                    .1
                    .split_whitespace()
                    .collect();
                if f[2] == pgid.to_string() && !matches!(f[0], "Z" | "X") {
                    out.push(pid);
                }
            }
            out
        }

        fn gone_within(pgid: u32, limit: Duration) -> bool {
            let began = Instant::now();
            while began.elapsed() < limit {
                if members(pgid).is_empty() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            false
        }

        // NFR-files-5
        #[test]
        fn when_the_parent_is_killed_the_whole_command_group_ends() {
            // the parent: starts a command in a group of its own (one that starts
            // another), then the watchdog for it, as AnyBot does
            let script = format!(
                "setsid sh -c 'sleep 1000 & sleep 1000' & P=$!; sleep 0.3; {ANYBOT} __anybot_watch $P $$ & echo $P; wait"
            );
            let mut parent = Command::new("/bin/sh")
                .args(["-c", &script])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut line = String::new();
            let mut out = std::io::BufReader::new(parent.stdout.take().unwrap());
            std::io::BufRead::read_line(&mut out, &mut line).unwrap();
            let pgid: u32 = line.trim().parse().unwrap();
            std::thread::sleep(Duration::from_millis(400));
            assert_eq!(members(pgid).len(), 3, "sh and two sleeps");
            // still there while the parent lives
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(members(pgid).len(), 3);
            parent.kill().unwrap(); // SIGKILL
            parent.wait().unwrap();
            assert!(
                gone_within(pgid, Duration::from_secs(3)),
                "{:?}",
                members(pgid)
            );
        }

        #[test]
        fn a_watchdog_leaves_when_its_group_is_gone() {
            let mut cmd = Command::new("sleep");
            cmd.arg("0.3").process_group(0);
            let mut c = cmd.spawn().unwrap();
            let mut dog = Command::new(ANYBOT)
                .args([
                    "__anybot_watch",
                    &c.id().to_string(),
                    &std::process::id().to_string(),
                ])
                .spawn()
                .unwrap();
            c.wait().unwrap();
            let began = Instant::now();
            while dog.try_wait().unwrap().is_none() {
                assert!(
                    began.elapsed() < Duration::from_secs(3),
                    "the watchdog stayed"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
        }

        fn mark(pid: u32) -> String {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            let f: Vec<&str> = stat
                .rsplit_once(')')
                .unwrap()
                .1
                .split_whitespace()
                .collect();
            f[19].to_owned()
        }

        // NFR-files-5
        #[tokio::test]
        #[cfg(target_os = "linux")]
        async fn groups_left_by_a_crash_are_ended_at_the_next_start() {
            let s = anybot_tools::test_support::setup("leftovers", 0).await;
            let start = || {
                let mut cmd = Command::new("sleep");
                cmd.arg("1000").process_group(0);
                cmd.spawn().unwrap()
            };
            let (mut left, mut other) = (start(), start());
            s.db.command_started(i64::from(left.id()), mark(left.id()), s.bot)
                .await
                .unwrap();
            // a number noted by the last run that now belongs to someone else
            s.db.command_started(i64::from(other.id()), "123".into(), s.bot)
                .await
                .unwrap();
            assert_eq!(anybot_files::end_leftovers(&s.db).await, 1);
            let began = Instant::now();
            while left.try_wait().unwrap().is_none() {
                assert!(began.elapsed() < Duration::from_secs(3), "not ended");
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(
                other.try_wait().unwrap().is_none(),
                "someone else's was ended"
            );
            assert!(s.db.take_command_groups().await.unwrap().is_empty());
            other.kill().unwrap();
            other.wait().unwrap();
        }
    }
}
