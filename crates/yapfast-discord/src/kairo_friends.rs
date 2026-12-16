//! Kairo's Relationship alerts: a notification when a friend is no longer
//! one and this account didn't end it. Discord sends the same
//! RELATIONSHIP_REMOVE whoever ends a friendship, so this account's own
//! unfriending and blocking, for a little while after each, are noted to
//! tell them apart.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Settings > Kairo's switch, on by default (the window sets it as it starts).
static ON: AtomicBool = AtomicBool::new(false);
/// The people this account just unfriended, blocked or turned away, and when.
static OWN: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
/// How long this account's own ending of a friendship is remembered.
const OWN_FOR: Duration = Duration::from_secs(120);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// This account is ending its friendship, or request, with `user`.
pub fn ending(user: &str) {
    let mut own = OWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    own.retain(|(_, when)| when.elapsed() < OWN_FOR);
    own.push((user.to_owned(), Instant::now()));
}

/// Whether this account itself just ended things with `user`.
pub fn ended_by_me(user: &str) -> bool {
    let mut own = OWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    own.retain(|(_, when)| when.elapsed() < OWN_FOR);
    own.iter().any(|(who, _)| who == user)
}

#[cfg(test)]
mod tests {
    #[test]
    fn own_endings_are_told_apart() {
        super::ending("7");
        assert!(super::ended_by_me("7"));
        assert!(!super::ended_by_me("8"));
    }
}
