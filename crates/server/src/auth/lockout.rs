//! Login failure counter: too many wrong passwords lock logins for a while.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Failures allowed before the first lock.
const FREE_FAILURES: u32 = 5;
/// Length of the first lock; each further failure doubles it.
const BASE_LOCK: Duration = Duration::from_secs(60);
/// Longest lock.
const MAX_LOCK: Duration = Duration::from_secs(24 * 3600);

/// Most client addresses remembered at once.
const MAX_IPS: usize = 4096;

/// Failure counter of one client address.
#[derive(Debug, Default)]
pub struct Lockout {
    failures: u32,
    locked_until: Option<Instant>,
    touched: Option<Instant>,
}

impl Lockout {
    /// Seconds still locked, or `None` if a login attempt may be checked.
    pub fn remaining(&self, now: Instant) -> Option<u64> {
        let until = self.locked_until?;
        let left = until.checked_duration_since(now)?;
        Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    /// Record a wrong password.
    pub fn failed(&mut self, now: Instant) {
        self.touched = Some(now);
        self.failures = self.failures.saturating_add(1);
        if self.failures >= FREE_FAILURES {
            let doublings = (self.failures - FREE_FAILURES).min(20);
            let lock = BASE_LOCK.saturating_mul(1 << doublings).min(MAX_LOCK);
            self.locked_until = Some(now + lock);
        }
    }
}

/// One counter per client address, so a stranger cannot lock the owner out.
/// In memory; a restart clears it. Bounded by [`MAX_IPS`] and idle expiry.
#[derive(Debug, Default)]
pub struct Lockouts {
    by_ip: HashMap<IpAddr, Lockout>,
}

impl Lockouts {
    /// Seconds `ip` is still locked, or `None`.
    pub fn remaining(&self, ip: IpAddr, now: Instant) -> Option<u64> {
        self.by_ip.get(&ip)?.remaining(now)
    }

    /// Record a wrong password from `ip`; returns the lock left, if any.
    pub fn failed(&mut self, ip: IpAddr, now: Instant) -> Option<u64> {
        if !self.by_ip.contains_key(&ip) && self.by_ip.len() >= MAX_IPS {
            self.make_room(now);
        }
        let entry = self.by_ip.entry(ip).or_default();
        entry.failed(now);
        entry.remaining(now)
    }

    /// Record a correct password from `ip`.
    pub fn succeeded(&mut self, ip: IpAddr) {
        self.by_ip.remove(&ip);
    }

    /// Drop idle entries; if still full, drop the least recently touched.
    fn make_room(&mut self, now: Instant) {
        self.by_ip.retain(|_, l| {
            l.touched
                .is_some_and(|t| now.saturating_duration_since(t) < MAX_LOCK)
        });
        if self.by_ip.len() >= MAX_IPS {
            let oldest = self
                .by_ip
                .iter()
                .min_by_key(|(_, l)| l.touched)
                .map(|(ip, _)| *ip);
            if let Some(ip) = oldest {
                self.by_ip.remove(&ip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NFR-set-6
    #[test]
    fn lock_doubles_after_five() {
        let t0 = Instant::now();
        let mut l = Lockout::default();
        for _ in 0..4 {
            l.failed(t0);
        }
        assert_eq!(l.remaining(t0), None);
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(60));
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(120));
        l.failed(t0);
        assert_eq!(l.remaining(t0), Some(240));
        assert_eq!(l.remaining(t0 + Duration::from_secs(241)), None);
    }

    #[test]
    fn success_resets_only_that_ip() {
        let t0 = Instant::now();
        let (a, b) = (IpAddr::from([1, 1, 1, 1]), IpAddr::from([2, 2, 2, 2]));
        let mut l = Lockouts::default();
        for _ in 0..5 {
            l.failed(a, t0);
            l.failed(b, t0);
        }
        l.succeeded(a);
        assert_eq!(l.remaining(a, t0), None);
        assert_eq!(l.remaining(b, t0), Some(60));
    }

    #[test]
    fn map_is_bounded() {
        let t0 = Instant::now();
        let mut l = Lockouts::default();
        for n in 0..(MAX_IPS as u32 + 10) {
            l.failed(
                IpAddr::from(n.to_be_bytes()),
                t0 + Duration::from_millis(n.into()),
            );
        }
        assert!(l.by_ip.len() <= MAX_IPS);
    }
}
