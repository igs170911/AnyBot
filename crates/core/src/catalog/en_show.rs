//! Texts of showing the Bot a job (English).

pub(super) static TABLE: &[(&str, &str)] = &[
    (
        "err.show_host_only",
        "You can only show a job on the host's own screen or browser",
    ),
    (
        "err.show_no_browser",
        "No browser can be started here to show the job in",
    ),
    (
        "err.show_gone",
        "This showing is gone; please show it again",
    ),
    (
        "err.show_empty",
        "No step is left, so there is nothing to learn",
    ),
    (
        "err.show_no_model",
        "The Bot's model did not answer. Your steps are kept, so you can try again: {why}",
    ),
    (
        "err.show_no_draft",
        "The Bot's model did not write a skill. Your steps are kept, so you can try again",
    ),
];
