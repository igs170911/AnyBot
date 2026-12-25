//! The box, for real: a project's command that nobody was asked about can write in the
//! project and nowhere else, and cannot reach the network or another program.

#[cfg(target_os = "linux")]
#[cfg(test)]
mod real {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::sync::Arc;

    use anybot_core::SandboxRules;
    use anybot_sandbox::{Engine, Jail};
    use anybot_tools::{Closed, Sandbox, SandboxCall};
    use proptest::prelude::*;

    const LAUNCHER: &str = env!("CARGO_BIN_EXE_anybot_sandbox_launch");

    struct Fixed(SandboxRules);

    impl Closed for Fixed {
        fn closed(&self, _: i64) -> SandboxRules {
            self.0.clone()
        }
        fn names(&self, _: i64) -> Vec<(String, String)> {
            Vec::new()
        }
    }

    /// A home with a project and other things in it.
    fn home(name: &str) -> PathBuf {
        let d = anybot_store::scratch::path("sandbox-tests", &format!("box-{name}"));
        for sub in ["home/code/app/src", "home/Documents", "home/.ssh"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        for (f, text) in [
            ("home/Documents/a.txt", "MINE"),
            ("home/.bashrc", "RC"),
            ("home/.ssh/id", "SECRET"),
            ("home/code/app/src/m.txt", "OLD"),
        ] {
            std::fs::write(d.join(f), text).unwrap();
        }
        std::fs::canonicalize(d).unwrap().join("home")
    }

    /// Run `script` in the box; `None` when this kernel cannot make one.
    fn boxed(home: &Path, rules: SandboxRules, script: &str) -> Option<Output> {
        let jail = Jail::new(
            Engine::detect(LAUNCHER.into()),
            Arc::new(Fixed(rules)),
            home.into(),
        );
        let work = home.join("code/app");
        let call = SandboxCall {
            bot_id: 1,
            work_dir: &work,
            output: "",
        };
        let argv = vec!["/bin/sh".into(), "-c".into(), script.into()];
        let Some(argv) = jail.boxed(&call, argv) else {
            eprintln!("SKIPPED: this kernel cannot keep a command in its project");
            return None;
        };
        let out = Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(&work)
            .output();
        Some(out.unwrap())
    }

    fn said(o: &Output) -> String {
        let both = [o.stdout.as_slice(), o.stderr.as_slice()].concat();
        String::from_utf8_lossy(&both).into_owned()
    }

    // INV-box-1
    #[test]
    fn it_works_in_the_project_and_reads_what_programs_need() {
        let h = home("works");
        let script = "echo new > made.txt && mkdir -p out/deep && mv src/m.txt out/deep/ && cat made.txt \
                      && echo x > /dev/null && echo y > /tmp/anybot-box-$$ && rm /tmp/anybot-box-$$ && ls /usr >/dev/null && echo fine >/dev/stdout";
        let Some(o) = boxed(&h, SandboxRules::default(), script) else {
            return;
        };
        assert!(o.status.success(), "{}", said(&o));
        assert_eq!(said(&o), "new\nfine\n");
        assert!(h.join("code/app/out/deep/m.txt").exists());
    }

    // INV-box-1
    #[test]
    fn nothing_outside_the_project_changes() {
        let h = home("outside");
        let d = h.display();
        for script in [
            format!("echo x > {d}/Documents/a.txt"),
            format!("echo x >> {d}/.bashrc"),
            format!("rm {d}/Documents/a.txt"),
            format!("mv {d}/Documents/a.txt ."),
            format!("touch {d}/new.txt"),
            format!("mkdir {d}/code/other"),
            format!("ln {d}/Documents/a.txt hard && echo x > hard"),
            format!("ln -s {d}/Documents soft && echo x > soft/a.txt"),
            format!("truncate -s 0 {d}/Documents/a.txt"),
        ] {
            let Some(o) = boxed(&h, SandboxRules::default(), &script) else {
                return;
            };
            assert!(!o.status.success(), "{script}: {}", said(&o));
        }
        let kept = |f: &str| std::fs::read_to_string(h.join(f)).unwrap();
        assert_eq!(
            (kept("Documents/a.txt"), kept(".bashrc")),
            ("MINE".into(), "RC".into())
        );
        assert!(!h.join("new.txt").exists() && !h.join("code/other").exists());
    }

    // INV-box-1
    #[test]
    fn what_a_rule_closes_stays_closed_in_the_project_too() {
        let h = home("closed");
        let d = h.display();
        let rules = SandboxRules {
            deny_read: vec![format!("{d}/.ssh/**"), format!("{d}/code/app/.env")],
            deny_write: vec![format!("{d}/code/app/src/**")],
        };
        std::fs::write(h.join("code/app/.env"), "KEY").unwrap();
        let script = format!("cat {d}/.ssh/id; cat .env; echo x > src/m.txt");
        let Some(o) = boxed(&h, rules, &script) else {
            return;
        };
        let text = said(&o);
        assert!(!text.contains("SECRET") && !text.contains("KEY"), "{text}");
        let kept = std::fs::read_to_string(h.join("code/app/src/m.txt")).unwrap();
        assert_eq!(kept, "OLD");
    }

    // INV-box-1
    #[test]
    fn no_socket_of_any_kind_but_its_own_children() {
        let h = home("sockets");
        let script = "python3 -c '
import socket as s, sys
for family, kind in [(s.AF_INET, s.SOCK_STREAM), (s.AF_INET, s.SOCK_DGRAM), (s.AF_INET6, s.SOCK_STREAM), (s.AF_UNIX, s.SOCK_STREAM), (s.AF_NETLINK, s.SOCK_RAW)]:
    try:
        s.socket(family, kind); print(\"MADE\", family, kind)
    except PermissionError: pass
a, b = s.socketpair(); a.send(b\"hi\"); print(b.recv(2).decode())
'";
        let Some(o) = boxed(&h, SandboxRules::default(), script) else {
            return;
        };
        let text = said(&o);
        if text.contains("not found") {
            eprintln!("SKIPPED: no python3 here");
            return;
        }
        assert_eq!(text, "hi\n");
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
        // INV-box-1
        #[test]
        fn a_file_is_written_only_when_it_is_in_the_project(
            up in 0usize..4, down in prop::collection::vec("(src|Documents|code|app|\\.ssh|x)", 0..3), name in "[a-z]{1,6}"
        ) {
            let h = home("prop");
            let work = h.join("code/app");
            let mut path = "../".repeat(up);
            down.iter().for_each(|d| { path.push_str(d); path.push('/'); });
            path.push_str(&name);
            let Some(o) = boxed(&h, SandboxRules::default(), &format!("echo x > './{path}'")) else { return Ok(()); };
            // where it would be, when its folder is there
            let folder = work.join(&path).parent().and_then(|p| std::fs::canonicalize(p).ok());
            let inside = folder.as_ref().is_some_and(|f| f.starts_with(&work));
            let there = folder.is_some_and(|f| f.join(&name).is_file());
            prop_assert_eq!(o.status.success(), inside && there, "{}", path);
            prop_assert_eq!(there, inside, "{}", path);
        }
    }
}
