//! The key a name is matched on in the catalogue: `artist.canonical_name`,
//! `genre.canonical_name` and `album.canonical_title`, and everything a
//! request folds to compare against them.
//!
//! It is `waveflow_core`'s `canonical_name` wherever that says anything, which
//! is what keeps the desktop and the server folding one name the same way. That
//! fold keeps letters and digits and turns the rest into spaces, so a name made
//! of nothing else — the album `░█░█░░█░█░█░`, an artist called `!?!` — folds to
//! the empty string, which the three columns refuse (issue #583: one such album
//! failed the scan of a whole library). Such a name is keyed on itself instead.
//!
//! The two forms cannot meet: a fold is letters, digits and single spaces, and
//! the fallback is taken only for a name that holds neither a letter nor a
//! digit. So no row written before this existed changes its key, and a name of
//! symbols never joins a name of words.

#[cfg(test)]
mod tests;

/// The key `name` is stored and matched under.
///
/// Empty only when `name` is empty or blank, which every writer rules out
/// before it asks.
pub fn canonical_key(name: &str) -> String {
    let folded = waveflow_core::scanner::canonical_name(name);
    if !folded.is_empty() {
        return folded;
    }
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
