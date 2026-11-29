//! The `state`s already presented (RFC-031 decision 3, *Concurrent calls*).

use std::collections::HashMap;
use std::sync::Mutex;

/// The most spent states held at once. Each is a 32-byte hash and an expiry.
pub const MAX_SPENT_STATES: usize = 65_536;

/// Why a `state` could not be reserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreserved {
    /// Another call holds it, or held it: an attempt is presented once.
    AlreadySpent,
    /// The set is full of entries still live. Nothing is evicted early, since
    /// an evicted `state` could be presented again, so it fails closed.
    Full,
}

/// A `state` is reserved by an atomic insert-if-absent, before the token
/// request, and stays spent until its attempt expires, whatever follows.
#[derive(Default)]
pub struct SpentStates {
    entries: Mutex<HashMap<[u8; 32], i64>>,
}

impl SpentStates {
    /// Reserves `state` until `expires_at`. Expired entries are pruned when
    /// the set is full, and only then is a new one refused.
    pub fn reserve(&self, state: &str, expires_at: i64, now_ms: i64) -> Result<(), Unreserved> {
        self.reserve_within(state, expires_at, now_ms, MAX_SPENT_STATES)
    }

    pub(super) fn reserve_within(
        &self,
        state: &str,
        expires_at: i64,
        now_ms: i64,
        capacity: usize,
    ) -> Result<(), Unreserved> {
        let key = crate::auth::security::token_hash(state);
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        // Spent, whether its attempt has expired or not: an expired attempt does
        // not open anyway, and a spent one never becomes usable again.
        if entries.contains_key(&key) {
            return Err(Unreserved::AlreadySpent);
        }
        if entries.len() >= capacity {
            entries.retain(|_, until| *until > now_ms);
            if entries.len() >= capacity {
                return Err(Unreserved::Full);
            }
        }
        entries.insert(key, expires_at);
        Ok(())
    }
}
