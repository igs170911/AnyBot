//! Skills shaped like the ones in Anthropic's open-source skills repo install and read
//! (NFR-skill-6). The folders are in `tests/fixtures/anthropics` and are served by the
//! fake GitHub; nothing goes to the network.

use std::path::Path;

use crate::fake::{FakeGithub, Repo};
use crate::github::{self, Source};
use crate::pending;
use crate::remote::Remote;

fn load(dir: &Path, base: &str, repo: &mut Repo) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let rel = format!("{base}/{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            load(&path, &rel, repo);
        } else {
            repo.files.insert(rel, std::fs::read(&path).unwrap());
        }
    }
}

// NFR-skill-6
#[tokio::test]
async fn skills_shaped_like_anthropics_install_and_can_be_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/anthropics");
    let mut repo = Repo::default();
    for name in ["algorithmic-art", "frontend-design", "mcp-builder"] {
        load(&root.join(name), &format!("skills/{name}"), &mut repo);
    }
    let fake = FakeGithub::start(repo).await.unwrap();
    let remote = Remote::fake(&fake.base);
    let db = anybot_tools::test_support::temp_db("skills-anthropic");
    for name in ["algorithmic-art", "frontend-design", "mcp-builder"] {
        let source = github::parse(&format!("o/r/skills/{name}"), &remote.raw).unwrap();
        assert!(matches!(source, Source::Dir { .. }));
        let got = github::fetch(&remote, &source).await.unwrap();
        let id = pending::stage(&db, "github", name, Some(got.hash), got.files)
            .await
            .unwrap();
        let done = pending::install(&db, id).await.unwrap().unwrap();
        assert_eq!(done.name, name);
        let md = db
            .skill_file(done.skill_id, "SKILL.md")
            .await
            .unwrap()
            .unwrap();
        let meta = crate::format::parse(&String::from_utf8_lossy(&md.content)).unwrap();
        assert_eq!(meta.name, name);
        assert!(!meta.description.is_empty());
    }
    let mcp = db.skill_by_name("mcp-builder").await.unwrap().unwrap();
    assert_eq!(mcp.scripts, 1);
    let files = db.skill_files(mcp.id, None).await.unwrap();
    assert!(
        files
            .iter()
            .any(|f| f.path == "reference/mcp_best_practices.md")
    );
}
