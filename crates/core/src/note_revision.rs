//! The optimistic-concurrency check of note writes (M5 W-3).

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
    }
}
