# RFC-034 — A podcast directory: finding a show without its feed

- **Status**: Proposed
- **Implemented by**: nothing yet. The pull requests are listed here as they
  land, in [the order of the work](#the-order-of-the-work). The *Status* field
  above never flips in this project; this line is the one that says what is
  running.
- **Date**: 2026-12-23
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-002](RFC-002-waveflow-server-v2.md),
  [RFC-025](RFC-025-smart-playlists-and-podcasts.md) (podcasts: the switch,
  the instance's list, the feed fetcher and its address rules; decision 8 is
  amended here)
- **Requires**: `waveflow-core` v2.5.0, which carries
  `waveflow_core::podcast::directory`. The server pins v2.4.0 today; moving the
  pin is its own pull request, the first of this RFC.
- **Answers**: [#498](https://github.com/InstaZDLL/waveflow-server/issues/498)

## Problem

Following a podcast in the web player means finding its feed address somewhere
else and pasting it in, and only an administrator may do that. The desktop app
has a **Discover** tab that finds shows without their address: a search by
name, a country's chart, that chart narrowed to a genre, and a button that
subscribes. A library served by this server has none of it.

Three things the issue left to decide were decided on 2026-12-23, and this RFC
is written around them:

- **the country is the server's**, one setting, not a preference of each
  account;
- **no switch of its own**: the directory is on while podcasts are;
- **every signed-in account may browse it and subscribe from it.**

## What the desktop does

Described in [the desktop's podcast page, "The directory"](https://github.com/InstaZDLL/WaveFlow/blob/main/docs/features/podcasts.md#the-directory).
What matters here:

- **The source** is the iTunes podcast directory, which needs no key:
  `itunes.apple.com/search` for a search,
  `itunes.apple.com/{country}/rss/toppodcasts` for a chart, narrowed by one of
  nineteen genre ids, and `itunes.apple.com/lookup` to get the feeds of a
  chart's shows, which a chart does not carry.
- **The parsing** is `waveflow_core::podcast::directory`. Every answer is
  bounded at 4 MiB before it is parsed, and what is kept of a show is bounded
  again: an id that is a positive integer, a title and an author as one line
  of plain text, a feed address the core's own rules accept, a picture over
  https only, at most 200 shows, each once. A field of the wrong type is read
  as absent.
- **The budget.** The directory answers a client past about twenty requests a
  minute with a 403. The app asks at most fifteen a minute and waits for a
  slot. It keeps a chart for six hours and a search for ten minutes, in memory
  only.
- **Subscribing** asks by the directory's id, and the feed it gets must be on
  the public internet.

## Decision 1 — the core's directory, and nothing written twice

The addresses asked and the reading of their answers are the core's:
`search_url`, `chart_url`, `lookup_url`, `parse_search`, `parse_chart`,
`country_code`, `search_term`, `GENRES`. The server writes none of it again, so
the two cannot drift, and a shape the directory changes is corrected once.

What the server writes is what the desktop's app crate holds and the core does
not: who asks, under which budget, what is kept and for how long, and who may
see it.

## Decision 2 — the server asks, never the browser

Every request to the directory leaves the server, through the outbound client
every other remote feature uses (`src/remote/outbound`). The browser contacts
nobody new and the content security policy does not change.

- **One host**, `itunes.apple.com`, over https, with redirects refused: an
  answer that points elsewhere is a failure, not a place to follow.
- **Bounded** at the core's 4 MiB, read with the bounded reader the feed
  fetcher uses, under a ten-second timeout.
- **What the directory sees**: the server's address, the term searched, the
  country. Never an account, never a library, never what is listened to.

## Decision 3 — no switch of its own

The directory is available exactly while `WAVEFLOW_PODCASTS` is on. With it
off, the routes of decision 8 contact nobody and refuse, as subscribing does
today. There is no setting to turn the directory off while podcasts are on.

The reason a second switch was considered is that the directory is one more
host contacted. It is one the operator accepts by turning podcasts on, and the
privacy guide says so at the place that switch is described.

## Decision 4 — the country is the server's

`WAVEFLOW_PODCAST_DIRECTORY_COUNTRY`: two letters, `us` by default, checked at
startup by the core's `country_code`, and a value it refuses stops the boot as
any other bad setting does.

- **It is not a parameter of a request.** A chart and a search are always the
  server's country's, so an account cannot make the server ask for another.
  That also keeps the cache of decision 5 small: one chart per genre.
- **The status route says which country it is**, so the web client can name
  it; it offers no picker.

## Decision 5 — one budget for the process, and a short memory

- **Fifteen requests a minute**, for the whole process, as on the desktop: the
  directory counts by address and the server has one. A request waits for a
  slot for at most five seconds and then answers `429` with `Retry-After`,
  without having contacted anybody.
- **Each account has its own share.** Now that every account may search
  (decision 6), one of them must not spend the instance's budget: an account
  gets at most six requests a minute that reach the directory, counted where
  the instance's are. A request answered from memory costs nothing.
- **Kept in memory only**: a chart for six hours, a search for ten minutes, a
  lookup for as long as the chart or search that needed it. At most 64
  searches, the oldest leaving first. Nothing is written to the database, and
  a restart forgets it all.
- **A failure is kept too, for a minute**, so that a directory that is down is
  not asked again by every keystroke.

## Decision 6 — every account browses and subscribes; managing stays the managers'

This amends [RFC-025](RFC-025-smart-playlists-and-podcasts.md) decision 8,
where the instance's list of channels was managed by administrators alone.

- **Browsing** the directory, a search or a chart, is open to every enabled
  account while podcasts are on.
- **Subscribing from the directory** is open to every enabled account. The
  channel joins the instance's one list and every account sees it, as a
  channel an administrator added.
- **Everything else stays the managers'**: subscribing to a **pasted** feed
  address, removing a channel, refreshing one, downloading and deleting
  episodes. A pasted address is a host a person chose; a directory's show is
  one of a public catalogue, and its feed is held to the public internet
  either way.
- **The bounds that make this safe to open.** The instance holds at most 500
  channels, as today. An account subscribes to at most twenty shows an hour.
  Subscribing fetches one feed under the bounds every feed already has, and
  downloads no episode: an episode is downloaded when a manager asks, so an
  account that subscribes spends none of the disk quota.
- **Subsonic is unchanged.** `podcastRole` stays what RFC-025 made it, the
  administrators' predicate, and `createPodcastChannel` still takes a feed
  address from a manager. A Subsonic client gains no directory.

## Decision 7 — subscribing by the directory's id

A subscription names a show by its id, never by an address the client sends.

- The server asks a **lookup** for the id unless it already holds the show's
  feed from a search, takes the feed address the directory gives, and passes it
  through `validate_feed_url` under the address policy every feed is held to.
  A feed on a private network is refused: a third party must not make the
  server reach into the operator's network.
- From there it is the existing subscription: the feed is fetched and read,
  and the channel is stored with its episodes or nothing is.
- **A show already followed is not an error.** The route answers the channel
  that exists. A channel remembers the directory's id it was subscribed by
  (`podcast_channel.directory_id`, a new nullable column), and a result of a
  search or a chart carries `channel_id` when its show is followed, matched by
  that id or by its feed address. That is what lets a chart, which has no feed
  addresses, say which of its shows are followed.

## Decision 8 — the routes

Under `/api/v2/podcasts/directory`, documented in the OpenAPI document:

| Route | Answers |
| --- | --- |
| `GET /api/v2/podcasts/directory` | whether it is available, the country, the genre ids |
| `GET /api/v2/podcasts/directory/search?term=` | up to 200 shows |
| `GET /api/v2/podcasts/directory/chart?genre=` | the country's chart, or one genre's |
| `GET /api/v2/podcasts/directory/shows/{id}/artwork` | the show's picture |
| `POST /api/v2/podcasts/directory/shows/{id}/subscription` | the channel, new or already there |

- **A show** is `id`, `title`, `author`, `genre_id`, `episode_count`,
  `explicit`, `has_artwork` and `channel_id`. **Never its feed address**: the
  server holds it, and a listing that gave it out would hand every account
  what RFC-025 shows to managers only.
- **The reads take a reading credential, the subscription a writing one**
  (`Caller<Reads>`, `Caller<Writes>`).
- **While podcasts are off** every one of them refuses without contacting
  anybody, with the answer subscribing gives today.
- **Errors**: `429` with `Retry-After` when the budget is spent, `502` when the
  directory failed or answered something unreadable, `404` for a show the
  directory does not know, `409` when the instance's list is full, `422` for a
  term or a genre that is not one.
- The term travels in the query string. Traces record the path only, as
  everywhere, so a search is not logged.

## Decision 9 — pictures come through the server

A show's picture is on the directory's own image host. The browser never asks
it: the artwork route fetches the picture the listing named, for a show the
server has just listed and for no other.

- **Only an id the server holds in memory** has a picture to fetch, so the
  route cannot be aimed at an address.
- **Held to what a podcast cover is held to**: https, the public internet,
  the remote artwork fetcher's bounds, and a body that is an image. It follows
  `WAVEFLOW_REMOTE_ARTWORK`: off, a show has no picture.
- **Kept in memory**, bounded in bytes, the least recently shown leaving
  first, and served with a private cache lifetime so a browser asks once.
  Never written to the artwork store: a show nobody subscribed to leaves
  nothing behind.
- **Four at a time**, on a budget apart from decision 5's, since the image
  host is not the one that counts requests.

Once a show is subscribed, its cover is the feed's own, fetched and stored as
every channel's is.

## Decision 10 — the web client

The Podcasts page gains a **Discover** tab beside the channels:

- a search field, the nineteen genres as filters with their names translated
  in the nine locales, and the chart of the server's country, named;
- each show with its picture, title, author and number of episodes, and one
  button: **Subscribe**, or **Open** for a show already followed;
- drawn with the virtual list the other long lists use;
- shown to every account while podcasts are on. What stays managers-only on
  the page (the feed field, refresh, remove, download) stays where it is.

## Decision 11 — what the documentation says

- **`docs/guides/privacy.md`**: the directory's host and its image host, what
  each is sent, and that both are contacted only while podcasts are on.
- **`docs/guides/operations.md`**: the country setting, the budget, and that
  every account may now add a channel to the instance's list.
- **`docs/guides/api-v2-guide.md`**: the routes of decision 8.
- **RFC-025**: a note at decision 8 pointing here.

## Left out

- **A country per account**, or a picker: decided against.
- **A switch of its own**: decided against.
- **Opening the pasted feed, or the management of channels, to every
  account.** Only the directory's subscription is opened.
- **A directory over Subsonic.** The API has no method for one.
- **Storing what was searched.** Nothing of the directory is written down.
- **Another directory** than iTunes'. The core reads this one.

## The order of the work

1. **The core pin**, v2.4.0 to v2.5.0, alone: what else the new tag brings
   into the build is weighed there.
2. **The server**: the setting, the client and its budget, the memory, the
   routes, the `directory_id` column, the opened subscription, and the guides.
3. **The web client**: the Discover tab and its strings.

## What is still open

- **The terms of the iTunes directory** for a server that queries it on behalf
  of several people have not been read against this use. The desktop makes the
  same requests for one person.
- **The explicit flag** is carried and shown; whether an instance may hide
  explicit shows is not decided.
- **Twenty subscriptions an hour and six requests a minute per account** are
  figures chosen here, not measured.
