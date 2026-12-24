//! `sign-release`: make the signed release list of a release, or a new release key.
//!
//! ```text
//! sign-release --new-key <key file>        write a new key (PKCS#8), print its public half
//! sign-release --key <key file> --version 0.2.0 --base <url> --out <folder>
//!              [--notes-zh <file.md>] [--notes-en <file.md>] <os>:<arch>:<program>…
//! ```
//!
//! The list goes to `<folder>/latest.json` and its signature to `latest.json.sig`;
//! each program's URL is `<base>/<version>/anybot-<os>-<arch>`, an installer with its ending
//! (`.pkg`, `.exe`, `.deb`, `.rpm`): copy them there. `--key none` writes the list without a signature.

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match anybot_update::sign_tool::run(&args) {
        Ok(said) => {
            println!("{said}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
