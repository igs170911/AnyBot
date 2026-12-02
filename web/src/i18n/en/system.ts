import type { Messages } from "../zh-TW";

export const system: Messages["system"] = {
  storage: {
    title: "Where your data lives",
    path: "Folder",
    copy: "Copy path",
    copied: "Path copied",
    total: "{size} in all",
    loadFailed: "Can't read the folder sizes",
    database: "Database",
    files: "Files",
    outputs: "Tool output and full prompts (kept 30 days)",
    backups: "Backups",
    temp: "Temporary (backups before edits)",
    logs: "Log files",
    download: "Download",
    other: "Other (keys, external agents)",
  },
  theme: {
    appearance: "Appearance",
    theme: "Theme",
    light: "Light",
    dark: "Dark",
    system: "Match system",
    loadFailed: "Could not load the setting",
  },
  language: {
    title: "Interface language",
    label: "Language",
    zh: "繁體中文",
    en: "English",
  },
  sandbox: {
    title: "Command sandbox",
    landlock:
      "Commands run inside a Linux Landlock sandbox and cannot read or change the files the Block rules list.",
    sandbox_exec:
      "Commands run inside a macOS sandbox-exec sandbox and cannot read or change the files the Block rules list.",
    missing: "This machine has no sandbox",
    missingHint:
      "This computer cannot keep commands inside a sandbox (for example an old Linux kernel). Bots set to “Follow the rules” ask you about every command; “Allow everything” is not affected.",
    loadFailed: "Could not read the sandbox status",
  },
  diag: {
    title: "Diagnostics",
    test: "Test {time}",
    sendFailed: "Could not send it",
    send: "Send a test event",
    recent: "Recent events",
  },
  cert: {
    uploadFailed: "Could not upload it",
    certFile: "Certificate file (.pem or .crt, with intermediates)",
    keyFile: "Private key file (.key or .pem)",
    use: "Use this certificate",
  },
  trust: {
    title: "Make a device trust AnyBot (once per device)",
    trusted: "This device trusts it",
    device: "Device",
    reopen: "Reopen {address}",
    qrAlt: "QR code to download the root certificate",
    scan: "Scan with your phone to download",
    note: "The first time a device opens it, check that the certificate fingerprint in the address bar matches the one above. That confirms you reached the right machine.",
    downloadProfile: "Download profile",
    downloadRoot: "Download root certificate",
    rootFile: "AnyBot-root-certificate.cer",
    fileNote: "({file})",
    ios: "iPhone / iPad",
    mac1: "Open the downloaded file and add it to “System” in Keychain Access",
    mac2: "In Keychain Access, double-click “AnyBot Root Certificate” › Trust › choose “Always Trust”",
    ios1: "Settings › Profile Downloaded › Install",
    ios2: "Settings › General › About › Certificate Trust Settings › turn on full trust for the AnyBot root certificate",
    android1:
      "Settings › Security › Install certificate › CA certificate, then pick the file you just downloaded",
    windows1:
      "Open the file › Install Certificate, and place it in “Trusted Root Certification Authorities”",
  },
  https: {
    title: "Connection",
    loadFailed: "Could not load the connection settings",
    blockedInstall:
      "Installing as an app (own window, Dock icon, add to home screen)",
    blockedNotify: "System notifications (even when the app is closed)",
    blockedCopy: "Copying straight to the clipboard (a fallback is used now)",
    using:
      "You are connected through {url}. That is fine on your network, but browsers do not allow these features over http:",
    switchHelp:
      "AnyBot issues its own certificate. Each device only needs to trust it once; renewal and IP changes are handled automatically.",
    custom:
      "Use my own certificate instead (for example Tailscale or your own domain)",
    ready: "https is on. The new address is {address}",
    goHttps: "Go to the https address",
    address: "Address",
    siteCert: "Site certificate",
    yourCert: "The certificate you uploaded, ",
    autoRenew: ", renewed automatically before it expires",
    useOwn: "Switch back to AnyBot’s own",
    fingerprint: "Root fingerprint",
    copied: "Copied",
    copy: "Copy",
    others: "Other addresses ({n})",
    expiry: "until {date}",
    date: "{y}-{m}-{d}",
  },
  files: {
    title: "File space",
    used: "files/ uses {size} ({n} files)",
    biggest: "Biggest files",
    none: "No files yet",
    max: "Largest file (MB)",
    maxHelp:
      "The biggest file a Bot may hand over; a folder counts as its zip.",
    loadFailed: "Could not read the file usage",
    saved: "Largest file",
  },
};
