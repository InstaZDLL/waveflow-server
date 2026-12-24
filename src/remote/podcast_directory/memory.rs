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
    shows: HashMap<u64, Show>,
    /// The latest moment a feed that has since left this record was said
    /// at. A show that left took the date of its feed with it: an answer
    /// older than this may be older than the feed it had, so it gives a
    /// show that has none no feed, and a subscription asks the directory.
    forgotten: Option<Instant>,
    /// The same for the pictures that left. A picture has no directory to
    /// be asked again, so an answer older than this still names one, as
    /// [`Named::sure`] says it is not.
    undrawn: Option<Instant>,
}

/// A remembered show: its feed and its picture's address, each with the
/// moment the directory said it.
struct Show {
    tick: u64,
    feed: Option<(Instant, String)>,
    picture: Option<(Instant, String)>,
    /// Whether the picture was named by an answer older than one that left
    /// this record, which may have named a later one.
    unsure: bool,
}

/// The address a show's picture is at, as far as this record knows.
#[derive(Clone)]
pub(super) struct Named {
    pub(super) address: String,
    /// `false` when a later answer may have named another before the show
    /// left this record: good enough to fetch from when nothing is held,
    /// and no reason to drop a picture that is.
    pub(super) sure: bool,
    /// The moment the directory said it.
    pub(super) at: Instant,
}

/// The address a picture already held is judged against: the one a show is
/// known to have now, and none when that is not known.
pub(super) fn judged(named: Option<&Named>) -> Option<&str> {
    named
        .filter(|named| named.sure)
        .map(|named| named.address.as_str())
}

/// `held`, unless `said` names something the directory said no earlier.
/// Whether it took its place.
fn newer(held: &mut Option<(Instant, String)>, said: Option<&String>, learned: Instant) -> bool {
    let Some(said) = said else { return false };
    let takes = held.as_ref().is_none_or(|(at, _)| learned >= *at);
    if takes {
        *held = Some((learned, said.clone()));
    }
    takes
}

fn latest(held: Option<Instant>, at: Instant) -> Option<Instant> {
    Some(held.map_or(at, |before| before.max(at)))
}

impl Remembered {
    /// Remembers `show`: its feed as the directory said it at `learned`, its
    /// picture as it did at `drawn`. The two differ for a chart, whose
    /// pictures are the chart's own and whose feeds a later lookup gave.
    ///
    /// An answer kept for hours is read again long after it was given, and a
    /// show's feed can move meanwhile: what a later answer said is never
    /// replaced by what an earlier one did, or a subscription would store
    /// the feed the show has left.
    pub(super) fn put(
        &mut self,
        show: &DirectoryShow,
        learned: Instant,
        drawn: Instant,
        most: usize,
    ) {
        self.tick += 1;
        let tick = self.tick;
        if !self.shows.contains_key(&show.id) && self.shows.len() >= most.max(1) {
            if let Some(oldest) = self
                .shows
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(id, _)| *id)
            {
                if let Some(left) = self.shows.remove(&oldest) {
                    if let Some((at, _)) = left.feed {
                        self.forgotten = latest(self.forgotten, at);
                    }
                    if let Some((at, _)) = left.picture {
                        self.undrawn = latest(self.undrawn, at);
                    }
                }
            }
        }
        let entry = self.shows.entry(show.id).or_insert(Show {
            tick,
            feed: None,
            picture: None,
            unsure: false,
        });
        entry.tick = tick;
        // A chart names no feed: it must not forget the one a search gave.
        let doubtful = entry.feed.is_none() && self.forgotten.is_some_and(|at| learned < at);
        if !doubtful {
            newer(&mut entry.feed, show.feed_url.as_ref(), learned);
        }
        // One that takes the place of a picture this record is sure of is
        // no older than it, and as sure.
        let unknown = entry.picture.is_none() || entry.unsure;
        if newer(&mut entry.picture, show.artwork_url.as_ref(), drawn) {
            entry.unsure = unknown && self.undrawn.is_some_and(|at| drawn < at);
        }
    }

    pub(super) fn feed(&self, id: u64) -> Option<String> {
        let (_, feed) = self.shows.get(&id)?.feed.as_ref()?;
        Some(feed.clone())
    }

    pub(super) fn picture(&self, id: u64) -> Option<Named> {
        let show = self.shows.get(&id)?;
        let (at, picture) = show.picture.as_ref()?;
        Some(Named {
            address: picture.clone(),
            sure: !show.unsure,
            at: *at,
        })
    }
}

/// The pictures kept, bounded in bytes and in number, the least recently
/// shown leaving first. A picture that could not be fetched is kept as its
/// absence, for a minute, so a list on screen does not ask for it at every
/// scroll.
#[derive(Default)]
pub(super) struct Pictures {
    tick: u64,
    pub(super) bytes: usize,
    kept: HashMap<u64, Kept>,
}

struct Kept {
    tick: u64,
    at: Instant,
    /// The address it was fetched from, or failed to be.
    source: String,
    /// The moment the directory said that address.
    drawn: Instant,
    picture: Option<Arc<Picture>>,
}

/// The bounds [`Pictures`] is kept under.
#[derive(Clone, Copy)]
pub(super) struct PictureBounds {
    /// How long an absence is held.
    pub(super) absence: Duration,
    pub(super) bytes: usize,
    /// How many entries, absences included: an absence weighs nothing, so
    /// the bytes alone would let them gather without end.
    pub(super) entries: usize,
}

impl Pictures {
    /// `None` when nothing is held for `id`; `Some(None)` when its absence is.
    ///
    /// `named` is the address the show's picture has now, when the show is
    /// still remembered and this record is sure of it: what was fetched from another address is the cover
    /// the show had, and is dropped rather than served.
    pub(super) fn get(
        &mut self,
        id: u64,
        named: Option<&str>,
        absence: Duration,
    ) -> Option<Option<Arc<Picture>>> {
        self.tick += 1;
        let tick = self.tick;
        let entry = self.kept.get_mut(&id)?;
        let moved = named.is_some_and(|named| named != entry.source);
        if moved || (entry.picture.is_none() && entry.at.elapsed() >= absence) {
            self.drop_entry(id);
            return None;
        }
        entry.tick = tick;
        Some(entry.picture.clone())
    }

    /// Keeps what a fetch from the address `fetched` gave for `id`, and
    /// answers what is held for it afterwards.
    ///
    /// That is not always what was given: of two fetches of one picture, the
    /// one that failed may end last, and it does not take away the picture
    /// the other brought. And a fetch may end after its show was named
    /// another picture (`named`, as for [`Self::get`]): what it brought is
    /// the cover the show had, and is neither kept nor answered. When the
    /// record is not sure which picture the show has (`named` is `None`),
    /// of two fetches from two addresses the one that ends last is not
    /// the one to keep: the address the directory said last is, and a
    /// picture kept from one said no earlier stays.
    pub(super) fn put(
        &mut self,
        id: u64,
        fetched: &Named,
        named: Option<&str>,
        picture: Option<Arc<Picture>>,
        bounds: PictureBounds,
    ) -> Option<Arc<Picture>> {
        let source = fetched.address.as_str();
        if named.is_some_and(|named| named != source) {
            return self.get(id, named, bounds.absence).flatten();
        }
        self.tick += 1;
        if picture.is_none() || named.is_none() {
            if let Some(entry) = self.kept.get_mut(&id) {
                let failed = picture.is_none() && entry.source == source;
                let unsure = named.is_none() && entry.source != source && entry.drawn >= fetched.at;
                if (failed || unsure) && entry.picture.is_some() {
                    entry.tick = self.tick;
                    return entry.picture.clone();
                }
            }
        }
        self.drop_entry(id);
        // An absence is otherwise looked at only when its own show is asked
        // for again, which for most never happens.
        let expired: Vec<u64> = self
            .kept
            .iter()
            .filter(|(_, entry)| entry.picture.is_none() && entry.at.elapsed() >= bounds.absence)
            .map(|(id, _)| *id)
            .collect();
        for id in expired {
            self.drop_entry(id);
        }
        let weight = picture.as_ref().map_or(0, |picture| picture.bytes.len());
        while self.bytes.saturating_add(weight) > bounds.bytes {
            let Some(oldest) = self.oldest(true) else {
                break;
            };
            self.drop_entry(oldest);
        }
        while self.kept.len() >= bounds.entries.max(1) {
            let Some(oldest) = self.oldest(false) else {
                break;
            };
            self.drop_entry(oldest);
        }
        self.bytes = self.bytes.saturating_add(weight);
        self.kept.insert(
            id,
            Kept {
                tick: self.tick,
                at: Instant::now(),
                source: source.to_owned(),
                drawn: fetched.at,
                picture: picture.clone(),
            },
        );
        picture
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.kept.len()
    }

    /// The entry shown longest ago; among those holding bytes when `heavy`.
    fn oldest(&self, heavy: bool) -> Option<u64> {
        self.kept
            .iter()
            .filter(|(_, entry)| !heavy || entry.picture.is_some())
            .min_by_key(|(_, entry)| entry.tick)
            .map(|(id, _)| *id)
    }

    fn drop_entry(&mut self, id: u64) {
        if let Some(entry) = self.kept.remove(&id) {
            if let Some(old) = entry.picture {
                self.bytes = self.bytes.saturating_sub(old.bytes.len());
            }
        }
    }
}
