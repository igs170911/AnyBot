//! What the box adds to Landlock: no sockets, and the few places outside the
//! project a command may write.
//!
//! Landlock (up to the versions kernels have now) says nothing about UDP or
//! about a socket that is a file, and through one of those (Docker's, the
//! desktop's, systemd's) a command could have work done outside the box. So
//! making a socket at all is refused, of any kind; a pair of connected ones
//! (`socketpair`) stays, programs talk to their own children with it. io_uring
//! is refused too, since it can make sockets without the system call.

use std::collections::BTreeMap;

use seccompiler::{BpfProgram, SeccompAction, SeccompFilter, TargetArch};

/// Places in the home folder where builds keep what they make again by themselves.
pub const BUILD_PLACES: &[&str] = &[".cache/go-build", ".npm/_logs"];
/// Places every program may write. Not `/dev` as a whole: it has the keyboard and disks too.
pub const SYSTEM_PLACES: &[&str] = &[
    "/tmp",
    "/dev/shm",
    "/dev/null",
    "/dev/zero",
    "/dev/full",
    "/dev/tty",
    "/dev/ptmx",
    "/dev/pts",
];

/// `socket` and `io_uring_setup` by number, on the processors this is built for; the x32 numbers
/// of an x86-64 kernel go the same way in.
#[cfg(target_arch = "x86_64")]
const REFUSED: &[i64] = &[41, 425, 0x4000_0000 + 41, 0x4000_0000 + 425];
#[cfg(any(target_arch = "aarch64", target_arch = "riscv64"))]
const REFUSED: &[i64] = &[198, 425];
#[cfg(not(any(
    target_arch = "x86_64",
    target_arch = "aarch64",
    target_arch = "riscv64"
)))]
const REFUSED: &[i64] = &[];

/// `EPERM`, what a refused call answers.
const EPERM: u32 = 1;

fn filter() -> Result<BpfProgram, String> {
    if REFUSED.is_empty() {
        return Err(super::words::NO_BOX.to_owned());
    }
    let arch = TargetArch::try_from(std::env::consts::ARCH).map_err(|e| e.to_string())?;
    let calls: BTreeMap<_, _> = REFUSED.iter().map(|n| (*n, Vec::new())).collect();
    SeccompFilter::new(
        calls,
        SeccompAction::Allow,
        SeccompAction::Errno(EPERM),
        arch,
    )
    .and_then(BpfProgram::try_from)
    .map_err(|e| e.to_string())
}

/// Whether sockets can be refused on this machine.
pub fn possible() -> bool {
    filter().is_ok() && std::path::Path::new("/proc/sys/kernel/seccomp/actions_avail").exists()
}

/// From now on this process, and what it starts, cannot make a socket.
pub fn close() -> Result<(), String> {
    seccompiler::apply_filter(&filter()?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_filter_can_be_made_here() {
        assert!(super::filter().is_ok_and(|f| !f.is_empty()));
    }
}
