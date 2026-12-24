//! What a chart's lookup adds to the shows the chart named.

use tokio::time::Instant;
use waveflow_core::podcast::directory::DirectoryShow;

use super::Listed;

/// A chart's show with what a lookup said `now` of it, when it said anything.
/// `drawn` is when the chart named its picture.
pub(super) fn detailed(
    mut show: DirectoryShow,
    mut drawn: Instant,
    looked_up: Option<&DirectoryShow>,
    now: Instant,
) -> Listed {
    let Some(looked_up) = looked_up else {
        return Listed {
            show,
            detailed: false,
            drawn,
        };
    };
    show.feed_url.clone_from(&looked_up.feed_url);
    show.episode_count = looked_up.episode_count;
    show.explicit = looked_up.explicit;
    // A chart names a sub-genre; a lookup its parent too.
    if show.genre_id.is_none() {
        show.genre_id = looked_up.genre_id;
    }
    if show.artwork_url.is_none() && looked_up.artwork_url.is_some() {
        show.artwork_url.clone_from(&looked_up.artwork_url);
        // This one the lookup said, and said now: dated from the chart, it
        // would give way to a picture a search named in between.
        drawn = now;
    }
    Listed {
        show,
        detailed: true,
        drawn,
    }
}
