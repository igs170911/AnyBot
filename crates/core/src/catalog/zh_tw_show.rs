//! Texts of showing the Bot a job (Traditional Chinese).

pub(super) static TABLE: &[(&str, &str)] = &[
    ("err.show_host_only", "示範只能在主機這台的畫面上做"),
    ("err.show_no_browser", "這台開不了瀏覽器，沒辦法在這裡示範"),
    ("err.show_gone", "這次示範已經不在了，請再示範一次"),
    ("err.show_empty", "一步都沒有留下，沒有東西可以學"),
    (
        "err.show_no_model",
        "Bot 的模型沒有回應，示範還留著，可以再試：{why}",
    ),
    (
        "err.show_no_draft",
        "Bot 的模型沒寫出技能，示範還留著，可以再試",
    ),
];
