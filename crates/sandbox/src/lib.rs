//! The command sandbox (#115, FR-files-6, FR-gate-17/18): every command and
//! terminal of a Bot starts inside it, closed to the paths the gate's 「block」
//! file rules name.
//!
//! * Linux: Landlock. The `anybot` binary starts itself as a launcher
//!   (`anybot __anybot_sandbox … -- argv`, see [`launch`]), closes itself in
//!   and then becomes the command. Landlock only allows, so the plan leaves the
//!   denied paths out of what is allowed (see `plan` for what follows).
//! * Linux also has the box ([`Engine::boxes`]): a command of a project the rules say
//!   nothing about runs without asking when it can only write in the project and has
//!   no network at all (seccomp refuses sockets, which Landlock cannot).
//! * macOS: `sandbox-exec -p <profile>` with a profile made from the same rules
//!   ([`profile`]).
//! * Neither: [`Engine::None`]. The gate then asks about every command in
//!   「照規則」 mode (FR-gate-19) and 管理 says so.

#[cfg(any(target_os = "linux", test))]
mod expand;
mod jail;
#[cfg(target_os = "linux")]
mod landlock_sys;
mod launch;
#[cfg(target_os = "linux")]
mod no_network;
#[cfg(any(target_os = "linux", test))]
mod plan;
mod profile;
mod spec;
mod words;

#[cfg(test)]
mod tests;

pub use jail::{Engine, Jail};
pub use launch::{LAUNCH_ARG, launch};
pub use profile::profile;
