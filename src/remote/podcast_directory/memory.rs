//! What the podcast directory's client keeps in this process: the budget of
//! requests, the shows that were listed, and their pictures. Nothing here is
//! written anywhere, and a restart forgets all of it.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::time::Instant;
use waveflow_core::podcast::directory::DirectoryShow;

use super::{lock, Picture};

/// The process's budget of requests: at most `per_window` in any `window`.
pub(super) struct Slots {
    per_window: usize,
    window: Duration,
    taken: Mutex<VecDeque<Instant>>,
}

impl Slots {
    pub(super) fn new(per_window: usize, window: Duration) -> Self {
        Self {
            per_window,
            window,
            taken: Mutex::default(),
        }
    }

    /// Takes a slot, waiting up to `wait` for one. `false` when none came
    /// free in time, and nothing was taken.
    pub(super) async fn take(&self, wait: Duration) -> bool {
        let deadline = Instant::now() + wait;
        loop {
            let free_at = {
                let mut taken = lock(&self.taken);
                let now = Instant::now();
                while taken
                    .front()
                    .is_some_and(|at| now.duration_since(*at) >= self.window)
                {
                    taken.pop_front();
                }
                if taken.len() < self.per_window {
                    taken.push_back(now);
                    return true;
                }
                match taken.front() {
                    Some(oldest) => *oldest + self.window,
                    None => return false,
                }
            };
            if free_at > deadline {
                return false;
            }
            tokio::time::sleep_until(free_at).await;
        }
    }
}

/// What is remembered of the shows that were listed, the least recently
/// listed leaving first.
#[derive(Default)]
pub(super) struct Remembered {
    tick: u64,
    shows: HashMap<u64, (u64, Option<String>, Option<String>)>,
}

impl Remembered {
    pub(super) fn put(&mut self, show: &DirectoryShow, most: usize) {
        self.tick += 1;
        let tick = self.tick;
        match self.shows.get_mut(&show.id) {
            Some(entry) => {
                entry.0 = tick;
                // A chart names no feed: it must not forget the one a search
                // gave.
                if show.feed_url.is_some() {
                    entry.1.clone_from(&show.feed_url);
                }
                if show.artwork_url.is_some() {
                    entry.2.clone_from(&show.artwork_url);
                }
            }
            None => {
                if self.shows.len() >= most.max(1) {
                    if let Some(oldest) = self
                        .shows
                        .iter()
                        .min_by_key(|(_, entry)| entry.0)
                        .map(|(id, _)| *id)
                    {
                        self.shows.remove(&oldest);
                    }
                }
                self.shows.insert(
                    show.id,
                    (tick, show.feed_url.clone(), show.artwork_url.clone()),
                );
            }
        }
    }

    pub(super) fn feed(&self, id: u64) -> Option<String> {
        self.shows.get(&id).and_then(|entry| entry.1.clone())
    }

    pub(super) fn picture(&self, id: u64) -> Option<String> {
        self.shows.get(&id).and_then(|entry| entry.2.clone())
    }
}

/// The pictures kept, bounded in bytes, the least recently shown leaving
/// first. A picture that could not be fetched is kept as its absence, for a
/// minute, so a list on screen does not ask for it at every scroll.
#[derive(Default)]
pub(super) struct Pictures {
    tick: u64,
    pub(super) bytes: usize,
    kept: HashMap<u64, (u64, Instant, Option<Arc<Picture>>)>,
}

impl Pictures {
    /// `None` when nothing is held for `id`; `Some(None)` when its absence is.
    pub(super) fn get(&mut self, id: u64, absence: Duration) -> Option<Option<Arc<Picture>>> {
        self.tick += 1;
        let tick = self.tick;
        let entry = self.kept.get_mut(&id)?;
        if entry.2.is_none() && entry.1.elapsed() >= absence {
            self.kept.remove(&id);
            return None;
        }
        entry.0 = tick;
        Some(entry.2.clone())
    }

    pub(super) fn put(&mut self, id: u64, picture: Option<Arc<Picture>>, most: usize) {
        self.tick += 1;
        if let Some((_, _, Some(old))) = self.kept.remove(&id) {
            self.bytes = self.bytes.saturating_sub(old.bytes.len());
        }
        let weight = picture.as_ref().map_or(0, |picture| picture.bytes.len());
        while self.bytes.saturating_add(weight) > most {
            let Some(oldest) = self
                .kept
                .iter()
                .filter(|(_, entry)| entry.2.is_some())
                .min_by_key(|(_, entry)| entry.0)
                .map(|(id, _)| *id)
            else {
                break;
            };
            if let Some((_, _, Some(old))) = self.kept.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(old.bytes.len());
            }
        }
        self.bytes = self.bytes.saturating_add(weight);
        self.kept.insert(id, (self.tick, Instant::now(), picture));
    }
}
