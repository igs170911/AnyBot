//! Portable Markdown export with YAML frontmatter and optimistic-concurrency
//! revision checks for knowledge workspace notes (M5 W-2, W-3).

/// Error returned when a versioned note write conflicts with the current revision.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoteWriteError {
    #[error("revision conflict: expected {expected}, current is {current}")]
    RevisionConflict { expected: u64, current: u64 },
}

/// Check optimistic concurrency before applying a note write (M5 W-3, INV-note-1).
/// Never silently allow last-writer-wins when `expected` disagrees with `current`.
pub const fn check_expected_revision(current: u64, expected: u64) -> Result<u64, NoteWriteError> {
    if current != expected {
        return Err(NoteWriteError::RevisionConflict { expected, current });
    }
    Ok(current.saturating_add(1))
}

/// Structured note snapshot ready for portable Markdown export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportableNote {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub created_at: String,
    pub revision: u64,
    pub tags: Vec<String>,
    pub source_refs: Vec<String>,
    pub summary: String,
    pub evidence: Vec<String>,
    pub related: Vec<String>,
    pub open_questions: Vec<String>,
}

/// Render an [`ExportableNote`] as portable Markdown with YAML frontmatter.
/// SQLite remains the live authority; this output is a read/backup/Obsidian export.
#[must_use]
pub fn to_portable_markdown(note: &ExportableNote) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("id: {}\n", yaml_scalar(&note.id)));
    out.push_str("schema_version: 1\n");
    out.push_str(&format!("title: {}\n", yaml_scalar(&note.title)));
    out.push_str(&format!("type: {}\n", yaml_scalar(&note.kind)));
    out.push_str(&format!("status: {}\n", yaml_scalar(&note.status)));
    out.push_str(&format!("created_at: {}\n", yaml_scalar(&note.created_at)));
    out.push_str(&format!("revision: {}\n", note.revision));
    out.push_str(&format!("tags: [{}]\n", join_yaml_list(&note.tags)));
    out.push_str(&format!(
        "source_refs: [{}]\n",
        join_yaml_list(&note.source_refs)
    ));
    out.push_str("---\n");
    out.push_str("# Summary\n");
    out.push_str(note.summary.trim());
    out.push('\n');
    if !note.evidence.is_empty() {
        out.push_str("## Evidence\n");
        for item in &note.evidence {
            out.push_str(&format!("- {}\n", item.trim()));
        }
    }
    if !note.related.is_empty() {
        out.push_str("## Related\n");
        for link in &note.related {
            let clean = link.replace(['[', ']', '\n', '\r'], "");
            out.push_str(&format!("- [[{clean}]]\n"));
        }
    }
    if !note.open_questions.is_empty() {
        out.push_str("## Open questions\n");
        for q in &note.open_questions {
            out.push_str(&format!("- [ ] {}\n", q.trim()));
        }
    }
    out
}

fn yaml_scalar(s: &str) -> String {
    let clean = s.replace(['\n', '\r'], " ");
    let escaped = clean.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn join_yaml_list(items: &[String]) -> String {
    items
        .iter()
        .map(|s| yaml_scalar(s))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod props_tests {
    use proptest::prelude::*;

    use super::*;

    // INV-note-1
    proptest! {
        #[test]
        fn revision_check_rejects_any_mismatch_and_increments_on_match(
            current in 0u64..10_000,
            expected in 0u64..10_000,
        ) {
            if current == expected {
                prop_assert_eq!(check_expected_revision(current, expected), Ok(current + 1));
            } else {
                prop_assert_eq!(
                    check_expected_revision(current, expected),
                    Err(NoteWriteError::RevisionConflict { expected, current })
                );
            }
        }

        #[test]
        fn portable_markdown_always_starts_with_valid_frontmatter_and_preserves_id(
            id in "[a-z0-9_-]{1,24}",
            title in "[^\\x00]{1,40}",
            revision in 1u64..1000,
        ) {
            let note = ExportableNote {
                id: id.clone(),
                title,
                kind: "knowledge".into(),
                status: "draft".into(),
                created_at: "2026-12-13T10:00:00Z".into(),
                revision,
                tags: vec!["rust".into()],
                source_refs: vec!["event:42".into()],
                summary: "Key finding".into(),
                evidence: vec!["unit test passed".into()],
                related: vec!["Architecture".into()],
                open_questions: vec!["Verify on prod".into()],
            };
            let md = to_portable_markdown(&note);
            let expected_id = format!("id: \"{id}\"\n");
            let expected_rev = format!("revision: {revision}\n");
            prop_assert!(md.starts_with("---\n"));
            prop_assert!(md.contains(&expected_id));
            prop_assert!(md.contains(&expected_rev));
            prop_assert!(md.contains("# Summary\n"));
            prop_assert!(md.contains("- [[Architecture]]\n"));
        }
    }
}
