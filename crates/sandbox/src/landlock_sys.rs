//! Landlock through the `landlock` crate (safe; the workspace forbids unsafe).

use std::path::PathBuf;

use landlock::{
    ABI, Access, AccessFs, BitFlags, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset,
    RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope,
};

use super::plan::Grant;

/// The newest Landlock version this code knows; older kernels get what they have.
const NEWEST: ABI = ABI::V5;
/// The oldest Landlock version the box is made with (V3 added truncating).
const BOX: ABI = ABI::V3;

/// Whether this kernel has Landlock turned on.
pub fn available() -> bool {
    Ruleset::default()
        .handle_access(AccessFs::from_all(ABI::V1))
        .and_then(Ruleset::create)
        .is_ok()
}

/// Whether this kernel can refuse every write, truncating too: what the box stands on.
pub fn holds_writes() -> bool {
    Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(BOX))
        .and_then(Ruleset::create)
        .is_ok()
}

/// The Landlock rights of a grant.
pub fn rights(g: Grant) -> BitFlags<AccessFs> {
    let mut r = BitFlags::<AccessFs>::empty();
    if g.read {
        r |= AccessFs::from_read(NEWEST);
    }
    if g.write {
        r |= AccessFs::from_write(NEWEST);
    }
    if g.list {
        r |= AccessFs::ReadDir;
    }
    if g.dir {
        r
    } else {
        r & AccessFs::from_file(NEWEST)
    }
}

/// From now on this process, and what it starts, may do only what `plan` allows.
/// For the box a kernel that cannot refuse every write is an error, and programs outside get no signals from it (where the kernel can).
pub fn restrict(plan: &[(PathBuf, Grant)], boxed: bool) -> Result<(), String> {
    let mut asked = Ruleset::default();
    if boxed {
        asked = asked
            .set_compatibility(CompatLevel::HardRequirement)
            .handle_access(AccessFs::from_all(BOX))
            .and_then(|r| {
                r.set_compatibility(CompatLevel::BestEffort)
                    .scope(Scope::Signal | Scope::AbstractUnixSocket)
            })
            .map_err(|e| e.to_string())?;
    }
    let mut set = asked
        .handle_access(AccessFs::from_all(NEWEST))
        .and_then(Ruleset::create)
        .map_err(|e| e.to_string())?;
    for (path, grant) in plan {
        let access = rights(*grant);
        // (Gone since the plan was made: nothing to allow there.)
        let Ok(fd) = PathFd::new(path) else { continue };
        if access.is_empty() {
            continue;
        }
        set = set
            .add_rule(PathBeneath::new(fd, access))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let status = set.restrict_self().map_err(|e| e.to_string())?;
    if status.ruleset == RulesetStatus::NotEnforced {
        return Err(super::words::NO_LANDLOCK.to_owned());
    }
    Ok(())
}

#[cfg(test)]
#[path = "landlock_sys_tests.rs"]
mod tests;
