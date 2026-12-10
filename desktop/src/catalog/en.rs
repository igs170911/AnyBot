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
    ("setup.choose", "Where do you want to use AnyBot?"),
    ("setup.local", "This computer"),
    (
        "setup.local_lead",
        "AnyBot runs on this computer and keeps its data here; nothing else is needed.",
    ),
    ("setup.local_go", "Use this computer"),
    ("setup.other", "Another computer"),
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
    ("trust.install", "Trust and connect"),
    (
        "trust.password",
        "The system asks for this computer's password once.",
    ),
    (
        "trust.failed",
        "Not trusted: {why}. You can also add it yourself:",
    ),
    (
        "trust.still",
        "the root is trusted, but this computer still does not accept the host's https certificate (an http:// address works too)",
    ),
    ("trust.retry", "Try again"),
    ("trust.other", "Use another address"),
    ("tray.open", "Open AnyBot"),
    ("tray.host", "Change host…"),
    ("tray.quit", "Quit AnyBot"),
    ("access.title", "Let AnyBot work this computer"),
    (
        "access.lead",
        "To see the screen, click and type for you, a Bot needs two macOS switches. System Settings is already open at the page.",
    ),
    ("access.accessibility", "Accessibility (click and type)"),
    ("access.screen", "Screen Recording (see the screen)"),
    ("access.on", "On"),
    ("access.open", "Open Settings"),
    (
        "access.how",
        "Turn on the switch for “AnyBot” in the list; this page goes on by itself. If macOS asks to “Quit & Reopen”, press it: AnyBot comes back.",
    ),
    (
        "access.skip",
        "Skip for now (Bots cannot work the computer yet)",
    ),
];
