//! Tests of a conversation's own copy, commits, getting a project and pull requests, with the real git.

use super::*;

pub(super) fn sh(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
    text(&out.stdout)
}

pub(super) fn put(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A place of its own, with a repository `app` that has one commit.
pub(super) fn place(name: &str) -> (PathBuf, PathBuf) {
    let base = anybot_store::scratch::path("files-repo", name);
    let _ = std::fs::remove_dir_all(&base);
    let app = base.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let base = base.canonicalize().unwrap();
    let app = base.join("app");
    sh(&app, &["init", "-q", "-b", "main"]);
    sh(&app, &["config", "user.name", "T"]);
    sh(&app, &["config", "user.email", "t@example.com"]);
    put(&app, "a.txt", "one\n");
    put(&app, "web/b.txt", "two\n");
    sh(&app, &["add", "."]);
    sh(&app, &["commit", "-qm", "first"]);
    (base, app)
}

/// `origin` is GitHub by name, and a folder here in truth.
fn on_github(base: &Path, app: &Path) -> PathBuf {
    let there = base.join("there.git");
    sh(base, &["clone", "-q", "--bare", "app", "there.git"]);
    let url = "https://github.com/me/app.git";
    let real = format!("url.{}.insteadOf", there.display());
    sh(app, &["config", &real, url]);
    sh(app, &["remote", "add", "origin", url]);
    sh(app, &["fetch", "-q", "origin"]);
    there
}

// INV-work-6
#[tokio::test]
async fn two_conversations_work_on_one_project_and_neither_touches_the_folder_it_came_from() {
    let (base, app) = place("copies");
    put(&app, "a.txt", "mine, not committed\n");
    let copies = base.join("copies");
    let one = own_copy(&app, &copies).await.unwrap();
    let two = own_copy(&app, &copies).await.unwrap();
    assert_ne!((&one.dir, &one.branch), (&two.dir, &two.branch));
    assert_eq!(
        std::fs::read_to_string(one.dir.join("a.txt")).unwrap(),
        "one\n"
    );
    assert_eq!(
        anybot_tools::paths::copied_from(&one.dir),
        Some(app.clone())
    );
    assert_eq!(anybot_tools::paths::copied_from(&app), None);

    for (c, text) in [(&one, "from one\n"), (&two, "from two\n")] {
        put(&c.dir, "a.txt", text);
        let repo = Repo::of(&c.dir).await.unwrap();
        repo.commit("fix", &["a.txt".into()]).await.unwrap();
        let s = repo.state().await.unwrap();
        assert!(s.own && s.files.is_empty(), "{s:?}");
        assert_eq!(s.branch.as_ref(), Some(&c.branch));
    }
    let mine = std::fs::read_to_string(app.join("a.txt")).unwrap();
    assert_eq!(mine, "mine, not committed\n");
    assert_eq!(sh(&app, &["log", "--format=%s"]), "first");
    assert_eq!(sh(&app, &["symbolic-ref", "--short", "HEAD"]), "main");
}

#[tokio::test]
async fn a_project_inside_a_repository_is_the_same_place_in_the_copy() {
    let (base, app) = place("inner");
    let c = own_copy(&app.join("web"), &base.join("copies"))
        .await
        .unwrap();
    assert!(c.dir.ends_with("app-1/web"), "{c:?}");
    assert_eq!(
        anybot_tools::paths::copied_from(&c.dir),
        Some(app.join("web"))
    );
    // files are named from the project, those beside it with the way there
    put(&c.dir, "b.txt", "new\n");
    put(&c.dir, "../a.txt", "new\n");
    let repo = Repo::of(&c.dir).await.unwrap();
    assert_eq!(repo.state().await.unwrap().files, ["../a.txt", "b.txt"]);
    repo.commit("both", &["../a.txt".into()]).await.unwrap();
    assert_eq!(repo.state().await.unwrap().files, ["b.txt"]);
}

#[tokio::test]
async fn a_copy_goes_away_only_when_everything_in_it_is_committed_and_its_branch_stays() {
    let (base, app) = place("drop");
    let c = own_copy(&app, &base.join("copies")).await.unwrap();
    put(&c.dir, "new.txt", "x\n");
    assert!(!drop_copy(&c.dir).await, "work would be lost");
    let repo = Repo::of(&c.dir).await.unwrap();
    repo.commit("new", &["new.txt".into()]).await.unwrap();
    assert!(drop_copy(&c.dir).await);
    assert!(!c.dir.exists());
    assert_eq!(sh(&app, &["log", "-1", "--format=%s", &c.branch]), "new");
    assert!(!drop_copy(&app).await, "the person's own folder never goes");
    assert!(app.join("a.txt").is_file());
}

#[tokio::test]
async fn what_cannot_be_copied_or_committed_says_why() {
    let (base, app) = place("why");
    let plain = base.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    // the scratch folder may itself be inside a repository
    sh(&plain, &["init", "-q"]);
    let copies = base.join("copies");
    assert_eq!(own_copy(&plain, &copies).await, Err(RepoError::Empty));
    let gone = Repo::of(&base.join("gone")).await;
    assert!(matches!(gone, Err(RepoError::None)));
    let repo = Repo::of(&app).await.unwrap();
    let none = repo.commit("x", &["a.txt".into()]).await;
    assert_eq!(none, Err(RepoError::Nothing));
    assert_eq!(repo.pull("s").await, Err(RepoError::NoGitHub));
}

#[cfg(unix)]
#[tokio::test]
async fn a_hook_that_refuses_leaves_new_files_as_they_were() {
    use std::os::unix::fs::PermissionsExt;
    let (_, app) = place("hook");
    let hook = app.join(".git/hooks/pre-commit");
    put(
        &app,
        ".git/hooks/pre-commit",
        "#!/bin/sh\necho no tests >&2\nexit 1\n",
    );
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    put(&app, "new.txt", "x\n");
    let repo = Repo::of(&app).await.unwrap();
    let got = repo.commit("x", &["new.txt".into()]).await;
    assert_eq!(got, Err(RepoError::Failed("no tests".into())));
    assert_eq!(sh(&app, &["status", "--porcelain"]), "?? new.txt");
}

/// A `gh` that keeps what it was told, and has a pull request once one was created.
#[cfg(unix)]
fn fake_gh(base: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let gh = base.join("gh");
    let script = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$@" >> gh.log
if [ "$2" = create ]; then touch made; exit 0; fi
[ -f made ] || { echo "no pull requests found for branch" >&2; exit 1; }
echo '{"number":7,"url":"https://github.com/me/app/pull/7","state":"OPEN","statusCheckRollup":[{"conclusion":"SUCCESS"},{"conclusion":""}]}'
"#;
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    gh.display().to_string()
}

#[cfg(unix)]
#[tokio::test]
async fn a_copy_becomes_a_pull_request_and_later_commits_go_to_the_same_one() {
    let (base, app) = place("pull");
    let there = on_github(&base, &app);
    let gh = fake_gh(&base);
    let c = own_copy(&app, &base.join("copies")).await.unwrap();
    let repo = Repo::of(&c.dir).await.unwrap();
    put(&c.dir, "a.txt", "fixed\n");
    repo.commit("fix a", &["a.txt".into()]).await.unwrap();
    let s = repo.state().await.unwrap();
    assert_eq!((s.base.as_deref(), s.unpushed), (Some("main"), 1));
    assert_eq!(s.commits, ["fix a"]);
    assert_eq!(s.github.as_deref(), Some("me/app"));
    assert_eq!(repo.pull_with(&[&gh], "spare").await, Ok(None));
    let main = Repo::of(&app).await.unwrap();
    let none = main.propose_with(&[&gh], "spare", "x", "").await;
    assert_eq!(none, Err(RepoError::Nothing), "nothing to propose there");

    let p = repo.propose_with(&[&gh], "spare", "Fix a", "why").await;
    let p = p.unwrap();
    assert_eq!((p.number, p.state.as_str()), (Some(7), "open"));
    assert_eq!((p.checks.passed, p.checks.pending), (1, 1));
    assert_eq!(
        sh(&there, &["log", "-1", "--format=%s", &c.branch]),
        "fix a"
    );
    assert_eq!(repo.state().await.unwrap().unpushed, 0);

    put(&c.dir, "a.txt", "better\n");
    repo.commit("more", &["a.txt".into()]).await.unwrap();
    repo.propose_with(&[&gh], "spare", "x", "").await.unwrap();
    assert_eq!(sh(&there, &["log", "-1", "--format=%s", &c.branch]), "more");
    let told = std::fs::read_to_string(base.join("gh.log")).unwrap();
    assert_eq!(told.matches("pr create").count(), 1, "{told}");
    let want = format!("--head {} --base main --title Fix a --body why", c.branch);
    assert!(told.contains(&want), "{told}");
}

#[tokio::test]
async fn work_on_main_goes_to_a_branch_of_its_own_and_without_gh_the_page_to_open_one_is_told() {
    let (base, app) = place("spare");
    let there = on_github(&base, &app);
    put(&app, "a.txt", "fixed\n");
    let repo = Repo::of(&app).await.unwrap();
    repo.commit("fix", &["a.txt".into()]).await.unwrap();
    let none = base.join("no-gh").display().to_string();
    let p = repo.propose_with(&[&none], "anybot/chat-3", "t", "b").await;
    let p = p.unwrap();
    assert_eq!(p.number, None);
    let page = "https://github.com/me/app/compare/main...anybot/chat-3?expand=1";
    assert_eq!(p.url, page);
    assert_eq!(sh(&there, &["log", "--format=%s", "main"]), "first");
    assert_eq!(
        sh(&there, &["log", "-1", "--format=%s", "anybot/chat-3"]),
        "fix"
    );
}
