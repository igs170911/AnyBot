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
    ("setup.local", "Use this computer"),
    (
        "setup.local_failed",
        "The AnyBot on this computer did not start. Try again, or enter another host.",
    ),
    ("setup.empty", "Enter the host's address"),
    ("setup.bad", "Not an address: {address}"),
    (
        "setup.unreachable",
        "Cannot reach {address}: is the host running, and are the address and port right?",
    ),
    ("setup.not_anybot", "{address} is not an AnyBot"),
    (
        "trust.title",
        "This computer does not trust the AnyBot root yet",
    ),
    (
        "trust.lead",
        "{address} uses a certificate AnyBot issued itself. Trust it once per computer; renewals and IP changes are handled after that.",
    ),
    ("trust.fingerprint", "Root fingerprint:"),
    (
        "trust.compare",
        "It must match the root fingerprint on the host's Manage › System › Connection, so you know it is the right host.",
    ),
    ("trust.open", "Open the root certificate"),
    (
        "trust.mac1",
        "Add it to the System keychain in Keychain Access",
    ),
    (
        "trust.mac2",
        "Double-click AnyBot root › Trust › choose Always Trust, then press Try again below",
    ),
    (
        "trust.linux",
        "Run this line in a terminal (it asks for your password), then restart AnyBot:",
    ),
    (
        "trust.no_root",
        "Cannot fetch the host's root certificate: does its https use your own certificate?",
    ),
    ("trust.retry", "Try again"),
    ("trust.other", "Use another address"),
    ("tray.open", "Open AnyBot"),
    ("tray.host", "Change host…"),
    ("tray.quit", "Quit AnyBot"),
];
