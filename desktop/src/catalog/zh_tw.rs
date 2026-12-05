//! The shell's words in Traditional Chinese.

pub(super) const TABLE: &[(&str, &str)] = &[
    ("setup.title", "連到你的 AnyBot"),
    ("setup.lead", "輸入主機的位址，之後打開就直接連上。"),
    ("setup.address", "主機位址"),
    ("setup.placeholder", "例如 10.0.0.5:7700"),
    ("setup.connect", "連線"),
    ("setup.empty", "請輸入主機位址"),
    ("setup.bad", "看不懂這個位址：{address}"),
    (
        "setup.unreachable",
        "連不上 {address}：主機有開嗎？位址和連接埠對嗎？",
    ),
    ("setup.not_anybot", "{address} 不是 AnyBot"),
];
