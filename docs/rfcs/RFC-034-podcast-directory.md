# RFC-034 — A podcast directory: finding a show without its feed

- **Status**: Proposed
- **Implemented by**: [#573](https://github.com/InstaZDLL/waveflow-server/pull/573)
  (the core pin) and
  [#574](https://github.com/InstaZDLL/waveflow-server/pull/574) (the server: decisions 1 to 9 and 11) and
  [#575](https://github.com/InstaZDLL/waveflow-server/pull/575) (the web
  client of decision 10). The *Status* field above never
  flips in this project; this line is the one that says what is running.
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
- **What the directory sees**: the server's address, its product name and
  version, the term searched, the country, and the ids of the shows looked up,
  the one being subscribed to among them. Never an account, never a library,
  never what is listened to.
- **A route's deadline is the sum of what it may wait for.** A chart is two
  requests, each of which may wait five seconds for a slot. A subscription is
  that wait, a lookup, a wait of at most five seconds for one of decision 6's
  two feed slots, and a feed, whose own timeout is twenty seconds by default:
  forty seconds, past the thirty of an ordinary request. So the search, the
  chart and the subscription sit outside the ordinary timeout, as the radio
  directory's routes do, under one that adds those waits, the requests and
  `WAVEFLOW_PODCAST_FEED_TIMEOUT_SECS` to it. Every wait has a bound of its
  own and answers `429` when it is spent, so no step is cut by the layer
  first. The status route and the artwork route stay under the ordinary one:
  a picture waits at most five seconds for a slot and is fetched in twenty.
- **A question outlives who asked it.** A request to the directory, and a
  subscription from its lookup to its write, run in a task of their own, and
  the route awaits what the task did. A tab that closes, or a deadline that
  fires, cancels nothing: the slot was spent, so the answer is kept.

## Decision 3 — no switch of its own

The directory is available exactly while `WAVEFLOW_PODCASTS` is on. With it
off, the routes of decision 8 contact nobody, and all but the status route
refuse, as subscribing does today. There is no setting to turn the directory off while podcasts are on.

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
  slot for at most five seconds, and a route that could not ask at all then
  answers `429` with `Retry-After`, without having contacted anybody.
- **Each account has its own share.** Now that every account may search
  (decision 6), one of them must not spend the instance's budget: an account
  gets at most six requests a minute that reach the directory, counted where
  the instance's are. A request answered from memory costs nothing, and a chart
  counts once, though it is two requests. So a chart spends one of the
  account's six and up to two of the instance's fifteen.
- **Kept in memory only**: a chart for six hours, a search for ten minutes, a
  lookup for as long as the chart or search that needed it. At most 64
  searches, the oldest leaving first. Nothing is written to the database, and
  a restart forgets it all.
- **A failure is kept too, for a minute**, so that a directory that is down is
  not asked again by every keystroke.
- **The same question asked twice at once is asked once.** Two accounts opening
  the same chart, or typing the same term, wait on one task and spend one
  slot.
- **A chart whose lookup failed is still a chart.** The shows are answered
  without what the lookup would have given, as the desktop does, and a show is
  still subscribed by its id. The chart is kept its six hours either way; only
  the lookup is tried again, no sooner than a minute later. A lookup is what
  says whether a show is explicit and how many episodes it has, so without one
  both are `null`, never a `false` that nobody read.
- **The shows listed are remembered apart from the answers**: for each, its
  feed address and the address of its picture, for at most 2,000 shows, the
  least recently listed leaving first. A list still on screen after its search
  left the memory keeps its pictures, and subscribing from it costs no lookup.
  Each is remembered as of the moment the directory said it: a chart kept six
  hours and read again does not put back the feed a show had before a later
  answer named another. A show that left the 2,000 took that date with it,
  so an answer older than a feed that left gives such a show no feed, and
  subscribing to it asks the directory. A picture has no directory to be
  asked again: an answer older than a picture that left still names the
  show's, which is fetched when none is held and replaces none that is.
  A listing says a show is followed by its directory id or by the feed
  remembered now, and by nothing else when none is. A subscription whose feed
  the directory replaced while it was fetched stores nothing, writes the
  show's id onto no channel that follows the feed it left, and answers `409`,
  so that asking again follows the feed the show has. Asking again is one
  more of the account's twenty an hour, and is refused as any other past
  them. The feed is judged as the write begins: one the directory names
  after that is as one named after the subscription, which no channel learns.
- **Whether a show is followed is never kept.** `channel_id` is read from the
  database for each answer, so a listing from memory does not go on saying
  *Subscribe* for a show somebody followed since.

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
  channels, as today, and a channel costs its rows, a cover and a refresh at
  every interval for as long as it stays. So, for an account that is not a
  manager:
  - **twenty attempts an hour**, counted when the server contacts anybody for
    it, a lookup or a feed, whether or not a channel comes of it;
  - **at most fifty channels standing** that it added (`created_by`), so one
    account cannot take the instance's list: it can add, and only a manager
    removes;
  - **at most 250 standing for such accounts together**, half the list, so
    that they cannot between them leave a manager no room;
  - **sixty channels an hour for the instance** from such accounts together;
  - **two feeds fetched at a time** for these subscriptions, another waiting
    at most five seconds for its turn.

  A manager is held to the 500 alone, as today. The fifty, the 250 and the
  sixty are counted again inside the write, as the 500 already is, so two
  subscriptions sent at once do not both pass a count made before either
  wrote.
- **A channel remembers how it came, and the counts read that.** A new column
  says whether it was added by a manager or by an account that was not one
  when it subscribed, written once and never worked out again from the
  account's role. Every channel that exists today was added by a manager.
  `created_by` goes to `NULL` when its account is deleted, so the account
  alone could not carry the count: a channel whose account is gone counts
  against no account's fifty and **still against the 250**, and an account
  promoted or demoted since moves no channel from one side to the other. The
  fifty are the channels an account added while it was not a manager.
- **Subscribing downloads nothing, and that is a limit of this RFC.** An
  episode is played from the server's copy, and a copy is made when a manager
  asks (RFC-025). So an account that subscribes spends none of the disk quota,
  and **cannot listen to what it just followed until a manager downloads
  episodes**. The web client says so where it subscribes (decision 10).
  Downloading on demand, under a quota of its own, is left to an issue of its
  own: it is a question of disk, not of a directory.
- **Subsonic is unchanged.** `podcastRole` stays what RFC-025 made it, the
  administrators' predicate, and `createPodcastChannel` still takes a feed
  address from a manager. A Subsonic client gains no directory.

## Decision 7 — subscribing by the directory's id

A subscription names a show by its id, never by an address the client sends.

- The server asks a **lookup** for the id unless it already holds the show's
  feed, from a search or a chart's lookup, takes the feed address the directory gives, and passes it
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
- **Held by the schema, not by the order of two requests.** `feed_url` stays
  unique, and `directory_id` is unique where it is not null. The show is looked
  for by its id before anything is counted, so a show followed from the
  directory answers its channel **even when the list is full or the account's
  hour is spent**. It is looked for by its feed once the feed is known, which
  costs a lookup when the server does not hold it, counted as any other. The
  directory's address is passed through `validate_feed_url` first and compared
  in the form a channel is stored in, so the same feed written two ways is not
  two channels. Both are looked for again inside the write, under the writer
  gate: of two accounts subscribing to the same show at once, one stores
  the channel and the other is answered that same channel, never a `409`. A
  test holds exactly that.
- **A channel a manager pasted is recognised.** When the show's feed is one the
  instance already follows without a directory id, the route answers that
  channel and writes the id onto it, so the chart knows it from then on. A
  channel that already carries another id is left as it is.
- The managers' route for a pasted address still refuses a feed already
  followed, as it does today.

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
- **While podcasts are off** the first route still answers, and says the
  directory is not available: it is how a client learns it without reading an
  error. The four others refuse without contacting anybody, with the answer
  subscribing gives today.
- **Errors**: `429` with `Retry-After` for what time gives back: a budget, an
  account's attempts, the instance's hour, a wait for a slot. `409`, with a
  code that says which, for what only a removal gives back: the instance's
  list, the accounts' half of it, or the account's fifty. `502` when the
  directory failed or answered something unreadable, `404` for a show the
  directory does not know, `422` for a term or a genre that is not one. A feed
  that cannot be fetched or read, or an address the policy refuses, answers
  what a pasted feed answers today, `422 feed_rejected` with its reason.
- The term travels in the query string. The server's traces record the path
  only, as everywhere, so the server does not log a search. **A reverse proxy
  in front of it logs what it is set to log**, and an access log that keeps
  query strings keeps the terms; the privacy guide says so rather than promise
  for a machine the server does not run.

## Decision 9 — pictures come through the server

A show's picture is on the directory's own image host. The browser never asks
it: the artwork route fetches the picture the listing named, for a show the
server has just listed and for no other.

- **Only an id the server remembers** (decision 5) has a picture to fetch, so
  the route cannot be aimed at an address.
- **Held to what a podcast cover is held to**: https, the public internet,
  the remote artwork fetcher's bounds, and a body that is an image. It follows
  `WAVEFLOW_REMOTE_ARTWORK`: off, a show has no picture.
- **One family of hosts**: a name under `mzstatic.com`, the directory's image
  host. A redirect is followed only to another name under it, each hop put
  through the same rules before it is contacted, as the fetcher every image
  from another host goes through already does. The core keeps any https address a listing
  names and only resizes that host's; the server fetches that host's and no
  other, so a listing cannot name a third party for the server to call. A show
  whose picture is elsewhere has none until it is subscribed.
- **Kept in memory**, at most 1 MiB a picture and 32 MiB together, the least
  recently shown leaving first, and served with a private cache lifetime so a browser asks once.
  A picture that could not be fetched is kept as its absence for a minute;
  pictures and absences together number at most 2,000, and an absence whose
  minute is over leaves when another picture is kept. A picture is kept with
  the address it came from: once a later listing names another for the show,
  it is fetched again, the next time the server is asked for it. A browser
  that holds the earlier one keeps it for its private lifetime, a day, since
  the route is named by the show and carries no validator.
  Never written to the artwork store: a show nobody subscribed to leaves
  nothing behind.
- **Four at a time**, on a budget apart from decision 5's, since the image
  host is not the one that counts requests. The image host sees the server's
  address and which pictures it asked for.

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
  the page (the feed field, refresh, remove, download) stays where it is;
- **it says what subscribing does**, before and after: the show is added for
  everybody on this server, and, to an account that is not a manager, that its
  episodes can be played once an administrator has downloaded them.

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
   routes, the `directory_id` column and its index, the column that says how
   a channel came, the opened subscription
   with its bounds, and the guides.
3. **The web client**: the Discover tab and its strings.

## What is still open

- **The terms of the iTunes directory**, read on 2026-12-23 before the
  server's pull request, on Apple's Search API page
  (`performance-partners.apple.com/search-api`), its archived developer
  documentation and its page for podcast creators. What they say:
  - the Search API is limited to "approximately 20 calls per minute (subject
    to change)", and large sites are asked to cache: decision 5's fifteen and
    its memory are inside both;
  - Apple tells creators that "developers of third-party podcasting services
    can add support for the Apple Podcasts catalog using the iTunes Search
    API", which is this use;
  - "promotional content", artwork included, may be used "only to promote
    store content", beside a badge linking to the store. The clause is written
    for music, video and apps; whether a podcast's cover in a podcast client is
    such content is **not said**, and no page read speaks of a server relaying
    or keeping a picture. An operator who would rather not show them turns
    `WAVEFLOW_REMOTE_ARTWORK` off, and the directory then lists shows without
    pictures;
  - nothing read speaks of a server asking on behalf of several people, nor
    documents the chart feed (`/{country}/rss/toppodcasts`), which the desktop
    reads too and Apple may withdraw without notice.

  None of it forbids what is built here; the picture clause is the one an
  operator may read differently.
- **Listening after subscribing.** Decision 6 leaves an account that is not a
  manager with a show it cannot play until a manager downloads. Whether such
  an account may download, and under which quota, is not decided here: it is
  [#571](https://github.com/InstaZDLL/waveflow-server/issues/571), which
  [RFC-035](RFC-035-podcast-downloads-for-every-account.md) answers.
- **The explicit flag** is carried and shown; whether an instance may hide
  explicit shows is not decided.
- **The figures of decisions 5 and 6** — six requests a minute and twenty
  attempts an hour per account, fifty channels standing and 250 together,
  sixty an hour for the instance, two feeds at a time, 2,000 shows remembered
  — are chosen here, not measured.
