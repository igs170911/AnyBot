//! The shell's words in English.

pub(super) const TABLE: &[(&str, &str)] = &[
    ("setup.title", "Connect to your AnyBot"),
    (
        "setup.lead",
        "Enter the host's address; next time it connects straight away.",
    ),
    ("setup.address", "Host address"),
    ("setup.placeholder", "for example 10.0.0.5:7700"),
    ("setup.connect", "Connect"),
    ("setup.empty", "Enter the host's address"),
    ("setup.bad", "Not an address: {address}"),
    (
        "setup.unreachable",
        "Cannot reach {address}: is the host running, and are the address and port right?",
    ),
    ("setup.not_anybot", "{address} is not an AnyBot"),
];
