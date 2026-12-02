//! Every error says what to do next (#291): a missing path offers names like
//! it and the work folder; edit_file names the nearest line or where the text is.

use serde_json::json;

use super::rig::rig;

#[tokio::test]
async fn a_missing_path_offers_names_like_it_and_the_work_folder() {
    let r = rig("next-path").await;
    r.write("src/main.rs", "fn main() {}\n");
    r.write("src/lib.rs", "\n");
    for tool in ["read_file", "list_dir", "search", "send_file"] {
        let args = if tool == "search" {
            json!({"pattern": "x", "path": "src/mian.rs"})
        } else {
            json!({"path": "src/mian.rs"})
        };
        let o = r.call(tool, args).await;
        assert!(o.is_error, "{tool}");
        assert!(o.text.contains("src/main.rs"), "{tool}: {}", o.text);
        assert!(
            o.text.contains(&r.work.display().to_string()),
            "{tool}: {}",
            o.text
        );
    }
    let o = r.call("read_file", json!({"path": "sr/main.rs"})).await;
    assert!(o.text.contains("你是不是要找 src"), "{}", o.text);
}

#[tokio::test]
async fn edit_names_the_nearest_line_or_every_place() {
    let r = rig("next-edit").await;
    r.write(
        "a.rs",
        "fn main() {\n    let total = 1;\n    let total = 1;\n    println!();\n}\n",
    );
    let o = r
        .call(
            "edit_file",
            json!({"path": "a.rs", "old_text": "    println!(x);", "new_text": "y"}),
        )
        .await;
    assert!(o.is_error);
    assert!(
        o.text.contains("read_file") && o.text.contains("第 4 行"),
        "{}",
        o.text
    );
    let o = r
        .call(
            "edit_file",
            json!({"path": "a.rs", "old_text": "let total = 1;", "new_text": "y"}),
        )
        .await;
    assert!(o.is_error && o.text.contains("第 2、3 行"), "{}", o.text);
    let o = r
        .call(
            "edit_file",
            json!({"path": "b.rs", "old_text": "x", "new_text": "y"}),
        )
        .await;
    assert!(o.is_error && o.text.contains("a.rs"), "{}", o.text);
}

#[tokio::test]
async fn a_trailing_ampersand_and_killing_anybot_are_refused_before_running() {
    let r = rig("next-precheck").await;
    let o = r
        .call("shell", json!({"command": "touch made.txt &"}))
        .await;
    assert!(o.is_error && o.text.contains("timeout"), "{}", o.text);
    assert!(!r.path("made.txt").exists());
    let me = std::process::id();
    let o = r
        .call("shell", json!({"command": format!("kill -9 {me}")}))
        .await;
    assert!(
        o.is_error && o.text.contains(&format!("kill {me}")),
        "{}",
        o.text
    );
    let o = r.call("shell", json!({"command": "echo fine 2>&1"})).await;
    assert!(!o.is_error && o.text.contains("fine"), "{}", o.text);
}
