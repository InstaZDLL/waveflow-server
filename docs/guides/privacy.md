# What leaves the server

Every host a WaveFlow Server can contact, what it sends there, when, and the
setting that stops it. This was written from the code (RFC-019 decision 4), and
the code is the authority if the two ever disagree: `src/remote/outbound/`,
`src/remote/enrichment/`, `src/remote/portrait/`, `src/remote/lrclib/`,
`src/remote/podcast/`, `src/services/remote_artwork/`,
`src/remote/radio_browser/`, `src/remote/scrobblers/` and
`src/remote/update_check/`.

**A server left at its defaults sends nothing on its own.** Booting makes no
request, and no background task does unless an operator configured it *and*,
for scrobbling, an account linked a destination — or, for podcasts, an
administrator subscribed to a feed, and, for comparing albums with
MusicBrainz, an owner or a manager enrolled a library. The clients are built
at boot; building one sends nothing. The one request a default server makes is one an
account asks for by name: the image of a radio station, fetched once when the
account sets it (below; `WAVEFLOW_REMOTE_ARTWORK=off` stops it). The update
check asks an administrator before it sends anything (below).

## Rules every request follows

All outbound clients are built by one function, `src/remote/outbound/mod.rs`:

- **No redirect is followed by the client.** A provider cannot bounce a
  request to another host. The one exception is the podcast fetcher, below,
  and the podcast covers and station images fetched under its rules: it
  follows at most five redirects by hand, and puts every hop through the
  same scheme and public-address checks as the first address before
  contacting it.
- **`HTTP_PROXY` and the other proxy variables are ignored.**
- **The User-Agent is `WaveFlowServer/<version>`**, for example
  `WaveFlowServer/2.0.0-beta.1`. Nothing else in it identifies the instance.
  The LRCLIB lookup and the radio directory append the project's address,
  as both ask; see below.
- TLS is rustls; a connection attempt may take a third of the request's
  timeout.
- No URL and no response body is written to the log.
- **Every answer is read under a ceiling** (RFC-023 decision 1): 2 MiB for an
  API answer, 10 MiB for an image, the podcast ceilings for a feed or an
  episode. An answer that announces more is refused
  unread; one that keeps coming is cut off at the line. Either is logged as a
  verdict, never with its URL or its body.

The server never turns a request it receives into a request of its own, with
seven exceptions: an administrator subscribing to a podcast, or asking for an
episode, which an operator switches on; an account browsing the podcast
directory or subscribing from it, which the same switch turns on; an account setting a radio
station's image, which an operator can switch off; a member browsing the radio
directory, which an operator switches on; a member looking a record up, or a
library's owner or manager approving a worker's job, which ask MusicBrainz
and which an operator switches on; an owner or a manager enrolling a library
for comparison with MusicBrainz, or asking for a pass over it, which an
operator switches on; and a sign-in through an
identity provider, which an operator switches on, and which asks that
provider to vouch for the person signing in — all seven below (the last under
[Signing in through an identity provider](#signing-in-through-an-identity-provider-oidc)). Radio
station stream URLs are stored and handed to clients, never fetched; remote entries in
an imported playlist are dropped; FFmpeg and ffprobe are only ever given local
files inside a library or the data directory, and are told so: every input is
passed with `-protocol_whitelist file`, so neither can open a network or
`concat:` resource whatever a file names inside it (RFC-023 decision 2).

## Metadata enrichment: Last.fm, Deezer, TheAudioDB

**Off by default.** On only for the providers named in
`WAVEFLOW_METADATA_PROVIDERS` (an ordered list of `lastfm`, `deezer`,
`theaudiodb`). With the list empty the engine is never built.

**When.** Only when a signed-in user reads about an artist: the native artist
page (`GET /api/v2/artists/{id}`, and the answers of the image-choice routes),
or Subsonic `getArtistInfo`, `getArtistInfo2`, `getSimilarSongs` and
`getSimilarSongs2`. The lookup runs in the background, only for providers whose
cached answer is missing or older than `WAVEFLOW_METADATA_TTL_DAYS` (30) — or
`WAVEFLOW_METADATA_MISS_TTL_DAYS` (7) when the provider knew nothing. Nothing
runs at boot or on a timer. There is no per-user opt-in: the operator's switch
covers every account.

**What.** The artist's display name as the catalogue holds it, and nothing
about who asked.

| Provider | Host (fixed) | Request | Credential sent |
| --- | --- | --- | --- |
| Last.fm | `ws.audioscrobbler.com` | `artist.getinfo`, then `artist.getsimilar` (limit 50), each with `artist=<name>`, `autocorrect=1` | the operator's `WAVEFLOW_METADATA_LASTFM_KEY`, in the query string |
| Deezer | `api.deezer.com` | `GET /search/artist?q=<name>` | none |
| TheAudioDB | `www.theaudiodb.com` | `GET /api/v1/json/<key>/search.php?s=<name>` | the operator's `WAVEFLOW_METADATA_THEAUDIODB_KEY`, in the path |

**Images.** With `WAVEFLOW_METADATA_IMAGES` on (the default), Deezer's answer
leads to one portrait download from `e-cdns-images.dzcdn.net` or
`cdn-images.dzcdn.net`, and TheAudioDB's to fanart from `r2.theaudiodb.com` or
`www.theaudiodb.com`. Last.fm image URLs are discarded and never fetched. Set
`WAVEFLOW_METADATA_IMAGES=off` and Deezer and TheAudioDB are not contacted at
all, since images are all they are asked for.

An image URL comes from a provider's answer, so it is treated as untrusted
before anything is fetched:

- https only, and the host must be on that provider's list above;
- the name is resolved first, and every address must be public: loopback,
  private, link-local, carrier-grade NAT, documentation and reserved ranges are
  refused, and IPv6 must be global unicast;
- the connection is pinned to the address that was checked;
- at most 10 MiB, of JPEG, PNG or WebP whose bytes match the declared type.

**Manual portrait search.** A user allowed to choose an artist's images can
search Deezer with text they type (`GET /api/v2/artists/{id}/image/candidates`,
at most 200 characters): one search, then up to 20 preview images. Available
only while `deezer` is configured and images are on.

**Pacing.** `WAVEFLOW_METADATA_RATE_PER_SEC` (4) requests a second per
provider, never faster than one every two seconds to TheAudioDB; at most 64
lookups waiting or running; each bounded by
`WAVEFLOW_METADATA_REQUEST_TIMEOUT_SECS` (10); replies capped at 2 MiB.

**Kept.** Last.fm's biography (HTML stripped) and similar artists' names and
scores; image files, under `artwork/` in the data directory by content hash.

## Lyrics: LRCLIB

**Off by default.** On only when `WAVEFLOW_LYRICS_PROVIDERS` names `lrclib`
([RFC-024](../rfcs/RFC-024-lyrics-stats-and-mixes.md)). It is a separate switch
from `WAVEFLOW_METADATA_PROVIDERS`, and naming a metadata provider does not turn
it on. With the list empty the lookup is never built.

**When.** Only when a signed-in user asks for the lyrics of a track that has
none of its own — no embedded lyrics, no `.lrc` or `.txt` beside the file, no
uploaded sheet: the native lyrics route and its download (which the web
client's playing screen and properties panel read), Subsonic
`getLyricsBySongId`, and `getLyrics` when no exactly matching track carries
lyrics. A track that has lyrics of its own is never looked up. Nothing runs at
scan time, at boot or on a timer. The answer is kept for
`WAVEFLOW_LYRICS_TTL_DAYS` (30), or `WAVEFLOW_LYRICS_MISS_TTL_DAYS` (7) when
LRCLIB had nothing; until then the track is not asked about again. A request
that fails is not kept, and the next ask tries again. There is no per-user
opt-in: the operator's switch covers every account.

**What.** One request per track, to a fixed host, with no credential:

| Host (fixed) | Request | Sent |
| --- | --- | --- |
| `lrclib.net` | `GET /api/get` | `artist_name` (the track's artist as displayed), `track_name` (its title), `album_name` (when it has one), `duration` (in seconds) |

The User-Agent is `WaveFlowServer/<version> (https://github.com/InstaZDLL/waveflow-server)`,
as LRCLIB asks clients to identify themselves; nothing in it names the instance
or the person listening. The request says nothing about who asked, but it is
made at the moment somebody plays the track, so LRCLIB sees this server's
address and what is being listened to here.

**Pacing.** `WAVEFLOW_LYRICS_RATE_PER_SEC` (2) requests a second; at most 64
lookups waiting or running; one request per track however many people ask at
once; each bounded by `WAVEFLOW_LYRICS_REQUEST_TIMEOUT_SECS` (10); replies
capped at 1 MiB. The person asking waits at most four seconds; a slower answer
is kept for the next listen.

**Kept.** In `waveflow.db`, keyed by a digest of what was sent: the synced and
plain lyrics, or that LRCLIB had none, and when to ask again. Nothing records
who asked.

## Radio directory: radio-browser.info

**Off by default.** On only when `WAVEFLOW_RADIO_DIRECTORY` is set. Off, the
directory's routes answer that it is off and no request is made; stations
already added from it are ordinary stations and stay.

**When.** Only when a signed-in account browses the directory — the web
client's Radio page, or the native `/api/v2/radio/directory` routes — or adds a
station from it that was not just listed. Nothing runs at boot, at scan time
or on a timer. **The server asks, never the browser**: the directory sees this
server's address, not the listener's.

**What.** Each request goes to one of radio-browser's mirrors, with no
credential:

| Host | Request | Sent |
| --- | --- | --- |
| `all.api.radio-browser.info` | `GET /json/servers` | Nothing: the list of mirrors, read once and kept six hours |
| a mirror under `*.api.radio-browser.info`, then `all.api.radio-browser.info` | `GET /json/stations/search` | The order (most played or trending), the page's offset, and what the member filtered by: a genre tag, a country code, text searched for in station names |
| the same | `GET /json/stations/byuuid` | The directory's id of a station being added, when it was not just listed |
| the same | `GET /json/tags`, `GET /json/countries` | Nothing: the lists the filters offer |

Only a mirror whose name ends in `.api.radio-browser.info` is taken from the
list. The User-Agent is `WaveFlowServer/<version> (https://github.com/InstaZDLL/waveflow-server)`,
as radio-browser asks; nothing in it names the instance or the person
browsing. No click or vote is reported back to the directory.

**Pacing.** At most two requests at once, whoever asked; each bounded by
`WAVEFLOW_RADIO_DIRECTORY_REQUEST_TIMEOUT_SECS` (10); replies capped at
1 MiB. An answer is kept in memory for
`WAVEFLOW_RADIO_DIRECTORY_CACHE_MINUTES` (30), so a list paged back and forth
asks nothing again.

**Kept.** Nothing on disk until a station is added: then it is the same
`radio_station` row a typed one is, its image fetched once under the rules of
[Podcast covers and station images](#podcast-covers-and-station-images). The
station's stream is still never fetched by the server. What was searched for
is held in memory with the answer, and is not written to a log.

## Approving a worker's job: MusicBrainz

**Off by default.** On when `WAVEFLOW_WORKERS`
([RFC-033](../rfcs/RFC-033-external-workers.md)) or `WAVEFLOW_MUSICBRAINZ`
is set: either builds the one MusicBrainz client, and an approval reads
through it whichever switch built it. With both off, an approval sends nothing
and answers that MusicBrainz is unavailable. Comparing a library's albums is
another matter, with switches of its own ([below](#completing-a-librarys-albums-musicbrainz)).

**When.** When a library's owner or a manager approves a job that fetches a
record, once per approval; and when somebody looks a record up, to choose the
edition a job is approved with or, where a library lets releases be asked
for, to find the record to ask for. A caller who may neither decide a job nor
ask for a release is refused before anything is sent. One case needs nobody:
a library whose policy is `auto` approves on its own a request that names its
edition, so the server reads that edition when the request arrives, and asks
again every fifteen seconds for as long as MusicBrainz has not answered.
For the workers, nothing else runs at boot, at scan time or on a timer.

**What.** With no credential:

| Host | Request | Sent |
| --- | --- | --- |
| `musicbrainz.org` | `GET /ws/2/release/{mbid}` | The MusicBrainz identifier of the edition approved or looked at, and the fields asked for with it |
| `musicbrainz.org` | `GET /ws/2/release?query=…` | The title and the artist searched for: what the person typed, or what the request being approved gave. Sent a second time as loose words when the exact phrase finds nothing |

A search is the one place where words a person typed leave the server. They
go to MusicBrainz as a query and nowhere else, and the server keeps no record
of them. The web client sends a member's search there only when the member
presses the button that asks for it under the library's own results, never as
they type. They reach the server in the address of the request, so a reverse
proxy in front of it holds them in its access log if it keeps one.

The User-Agent is `WaveFlowServer/<version> ( https://github.com/InstaZDLL/waveflow-server )`,
as MusicBrainz asks; nothing in it names the instance, the library or the
person approving. The answer — the release, its group and its tracklist — is
frozen into the job, where the worker reads it.

**Pacing.** One request every 1.1 seconds at most, for the whole instance, as
MusicBrainz asks; each bounded by `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS`
(15).

## Completing a library's albums: MusicBrainz

**Off by default, twice.** The operator sets `WAVEFLOW_MUSICBRAINZ`
([RFC-032](../rfcs/RFC-032-musicbrainz-library-enrichment.md)), and then an
owner or a manager of each library enrols it. Neither does anything without the
other, an upgrade changes neither, and `WAVEFLOW_WORKERS` allows no part of
this.

**When.** On its own, in the background: at boot, after a scan, when a library
is enrolled, and when an owner or a manager asks. It goes through every album of
the enrolled libraries, once each, then again when the album changes, when its
match is accepted, or thirty days after nothing was found. While `credits` is
among `WAVEFLOW_MUSICBRAINZ_FIELDS`, an album that was applied before the server
kept credits, or while the field was left out, has its release read again for
them: once if MusicBrainz answers, and at a later pass if it did not. While
`covers` is among them, an applied album with no cover of its own — none from
its files, whether or not the archive gave it one before — has the Cover Art
Archive asked for one. An answer ends the asking, "there is none" included; an
error, a `503` for one, does not, and the album is asked about again at a later
pass. One thing asks again after an answer: an image that was fetched and whose
file the server no longer holds, which its daily sweep of the image store finds,
is asked for once more.

**What.** With no credential:

| Host | Request | Sent |
| --- | --- | --- |
| `musicbrainz.org` | `GET /ws/2/release?query=…` | The album's title and its artist. Sent a second time as loose words when the exact phrase finds nothing |
| `musicbrainz.org` | `GET /ws/2/release/{mbid}` | The MusicBrainz identifier of a release found that way, or the one the files already carry, and the fields asked for with it |
| `coverartarchive.org` | `GET /release/{mbid}/front-500`, then `GET /release-group/{mbid}/front-500` when the release has no cover | The MusicBrainz identifier of the release an applied album was matched with, or of its release group. Nothing of the library's own |
| `archive.org` and its hosts | `GET` of the image the archive's answer redirects to | The address the archive gave, which names the release and the image |
| `musicbrainz.org` | `GET /ws/2/artist?query=…` | The name of an artist of the library, when neither its files nor a matched album give a MusicBrainz artist that can be read: they name none, or MusicBrainz does not know or refuses the one they name |
| `musicbrainz.org` | `GET /ws/2/artist/{mbid}` | The MusicBrainz identifier of an artist: the one the files carry, the one a matched album credits, or the one an owner or a manager is accepting |

The cover is fetched over https only, each redirect followed by the server
itself and refused when it leaves those hosts or resolves to an address that is
not public, and what comes back is kept only if it is a JPEG, PNG or WebP image
under ten mebibytes. Each question to the archive waits its turn at the pace of
the requests to MusicBrainz; the redirects it answers with are followed at once.

Track titles, lengths and numbers are compared on the server with the release it
received, and are never sent. Nor is anything about the members: who listens to
what, or who enrolled the library. The User-Agent and the pace are those of the
section above, and so is the request's deadline.

**Stopping it.** Taking the library out stops the requests about it from the
next album on: one already being looked up may still send the few requests it has
left, and their answer is thrown away.

**Kept.** For each album, the release it was matched with — identifiers, title,
artist, dates, country, number of tracks, genres — with a score, and the
recording each track was paired with, and who accepted or refused it. Read by the
library's owner and managers only, and deleted with the album. What an accepted
match fills, genres, dates and a cover, shows to every member like a tag would, and so do
the credits it gives a track: the names of who wrote, played and recorded it, in
the track's properties. The API answers each name with its MusicBrainz artist
identifier, where MusicBrainz gave one.

For each artist, the MusicBrainz artist it was compared with — identifier, name,
what tells it from its namesakes, kind, country, area, the years it began and
ended, genres — with a score, and who accepted or refused it. Until it is
accepted, only the library's owners and managers read it, in the review. From
then the artist's page shows those facts to every member who can read the
artist, without the score or who decided. Deleted with the artist.
A library taken out during a pass has no more of its artists' names sent, from
the next one on.

## Scrobbling: ListenBrainz, Maloja, Last.fm

**Two switches.** The operator publishes destinations; then **each account
decides for itself** by linking one. Nothing is queued for an account that
linked none, and linking sends nothing — it only stores the account's secret,
encrypted under the instance key.

| Variable | Default |
| --- | --- |
| `WAVEFLOW_SCROBBLE_LISTENBRAINZ_URL` | `https://api.listenbrainz.org` |
| `WAVEFLOW_SCROBBLE_MALOJA_URL` | none |
| `WAVEFLOW_SCROBBLE_LASTFM_URL` | `https://ws.audioscrobbler.com`, usable only with `WAVEFLOW_SCROBBLE_LASTFM_API_KEY` and `WAVEFLOW_SCROBBLE_LASTFM_SECRET` |

Setting a variable to the empty string publishes no destination for that
provider. A user picks a destination by name, never by URL. Destinations must
be https; plain http needs `WAVEFLOW_SCROBBLE_ALLOW_PLAINTEXT` (off) and a
host written as a loopback or private address, `localhost`, or a name ending
`.localhost`, `.local`, `.internal` or `.home.arpa`. Private hosts are allowed
on purpose — Maloja is self-hosted — so no address filtering applies here.

**When.** A listen is queued only when a client reports a finished play
(`submission=true`, native `POST /api/v2/scrobbles` or Subsonic `scrobble`).
"Now playing" is never sent anywhere. A background drain sends the queue once
at boot and then every `WAVEFLOW_SCROBBLE_DRAIN_INTERVAL_SECS` (60): one listen
per request, at most `WAVEFLOW_SCROBBLE_BATCH` (50) per pass, each bounded by
`WAVEFLOW_SCROBBLE_REQUEST_TIMEOUT_SECS` (30), retried with backoff up to
`WAVEFLOW_SCROBBLE_MAX_ATTEMPTS` (30). A track with no title or no credited
artist is not sent.

**What.**

| Destination | Request | Fields | Credential |
| --- | --- | --- | --- |
| ListenBrainz | `POST {base}/1/submit-listens` | `listened_at`, `artist_name` (credited artists joined with `, `), `track_name`, and when known `release_name`, `duration_ms`, `recording_mbid`; `submission_client` `WaveFlow Server` and its version | the account's user token, in `Authorization: Token …` |
| Maloja | `POST {base}/apis/mlj_1/newscrobble` | `title`, `artists`, `time`, and when known `album`, `albumartists`, `length` | the account's key, in the JSON body |
| Last.fm | `POST {base}/2.0/` `track.scrobble` | `artist`, `track`, `timestamp`, and when known `album`, `albumArtist`, `duration`, `mbid` | the account's session key `sk`, the operator's `api_key`, and an `api_sig` computed with the operator's secret — the secret itself is never sent |

**Linking Last.fm.** The browser is sent to `www.last.fm` to approve the
application, with a callback to `WAVEFLOW_PUBLIC_URL`; the server then calls
`auth.getSession` once to obtain the session key. The command-line journey
(`scrobble authorize`, `scrobble exchange`) calls `auth.getToken` and then
`auth.getSession`. Each of these calls is bounded by
`WAVEFLOW_SCROBBLE_REQUEST_TIMEOUT_SECS` like a listen.

## Podcasts: the feeds an administrator subscribes to

**Off by default.** On only with `WAVEFLOW_PODCASTS=on`
([RFC-025](../rfcs/RFC-025-smart-playlists-and-podcasts.md)). Off, no feed is
fetched and no episode is downloaded, whatever is stored.

**Which hosts.** The ones an administrator names: the feed address they
subscribe to, the enclosure addresses that feed lists, and every redirect
either answers with, up to five. Not a fixed list — which is why every address
is checked before it is contacted:

- http or https (http only while `WAVEFLOW_PODCAST_ALLOW_HTTP` is on, the
  default), no user name or password in the address;
- the name is resolved first, and every address must be public, by the same
  rules as the portrait fetcher above; the connection is pinned to the address
  that was checked, and a redirect is checked the same way before it is
  followed — and refused if it would leave https for http, whatever
  `WAVEFLOW_PODCAST_ALLOW_HTTP` says, so a token sent over https is not
  handed on in clear by a redirect (an address typed or listed as http is
  sent in clear from the start, which is what the switch admits);
- a feed is at most `WAVEFLOW_PODCAST_MAX_FEED_BYTES` (16 MiB) within
  `WAVEFLOW_PODCAST_FEED_TIMEOUT_SECS` (20); an episode at most
  `WAVEFLOW_PODCAST_MAX_EPISODE_BYTES` (1 GiB) within
  `WAVEFLOW_PODCAST_DOWNLOAD_TIMEOUT_SECS` (1800), and every stored episode
  together at most `WAVEFLOW_PODCAST_QUOTA_BYTES` (20 GiB). An account that
  is not an administrator has an episode fetched only from a show of the
  directory, never from a feed an administrator pasted, and within
  `WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES` (2 GiB) and ten downloads an hour.

**When.** When an administrator subscribes (the feed is read once before it is
stored), when one asks for a refresh, every
`WAVEFLOW_PODCAST_REFRESH_INTERVAL_SECS` (six hours; `0` for never) — the first
one interval after boot, not at boot — and when an account asks for an
episode: an administrator for any, any other account for one of a show of the
directory (RFC-035). Which account asked for which episode is kept by the
server and shown to no other account.
**Never while somebody listens**: an episode is downloaded once and played from
the server's disk, so the podcast host sees the server, once, and no listener.

**What.** A plain `GET` with the server's User-Agent and nothing about who
asked. The channel's cover is fetched by the server too — see the next
section — and handed to clients by hash, so no client needs to contact the
feed's host for it.

**Kept.** The channel's title, description, links and cover address; each
episode's title, description, dates, duration and enclosure address; the
downloaded files, under `podcasts/` in the data directory, named by the
episode's id. The feed address is shown to administrators only — a private
feed carries its subscriber's token in its path or its query — and every other
account is shown at most its scheme and host. Enclosure addresses are shown to
nobody. No feed or enclosure address, and no part of a response, is written to
the log.

## The podcast directory

**On while podcasts are, and only then**
([RFC-034](../rfcs/RFC-034-podcast-directory.md)): it has no switch of its own.
Turning `WAVEFLOW_PODCASTS` on is also accepting the two hosts below.

**Which hosts.** `itunes.apple.com`, the iTunes podcast directory, over https,
for a search, a chart and a lookup; and, for a show's picture, a name under
`mzstatic.com`, the directory's image host, and no other — a picture the
directory names anywhere else is not fetched. A redirect from the directory is
a failure, not a place to follow; a redirect from the image host is followed
only to another name under `mzstatic.com`.

**When.** When an account opens the Discover tab, searches, or subscribes to a
show the server holds no feed for. **Every enabled account may**, not
administrators alone. The server asks, never the browser, and at most fifteen
times a minute whoever asks; an account at most six times a minute. A chart is
kept six hours and a search ten minutes, so the same question is not asked
twice.

**What.** A plain `GET` with the server's User-Agent: the term searched, the
country `WAVEFLOW_PODCAST_DIRECTORY_COUNTRY` names, and the ids of the shows
looked up, the one being subscribed to among them. Never an account, never a
library, never what is listened to. The image host is sent the address of the
pictures asked for.

**Kept.** In memory only: the answers, the feed and picture address of the
shows that were listed (2,000 at most), and their pictures (32 MiB at most). A
restart forgets all of it, and nothing of a search is written to the database.
A show that is subscribed becomes a channel like any other, with the id the
directory gives it. **The server's log holds no search**: its traces record a
request's path, and the term travels in the query string. A reverse proxy in
front of the server logs what it is set to log; one that keeps query strings
keeps the terms searched.

## Podcast covers and station images

**On by default; `WAVEFLOW_REMOTE_ARTWORK=off` stops both**
([RFC-025](../rfcs/RFC-025-smart-playlists-and-podcasts.md), amended). Off, the
addresses are still stored and nothing is fetched; images already fetched stay
shown.

**Which hosts.**

- **A podcast cover**: the host the feed names for its image — the feed's own
  host, or another one the feed chose, such as a CDN — and every redirect it
  answers with, up to five. Only while `WAVEFLOW_PODCASTS` is on.
- **A station image**: the host in the address an account typed as its
  station's image, or the one the radio directory gave for a station the
  account added from it, and its redirects, up to five. Nothing is fetched for a
  station without one.

Every address is held to the podcast fetcher's rules, above: http or https
(plain http for a cover only while `WAVEFLOW_PODCAST_ALLOW_HTTP` is on; always
for a station image, as for its stream), no user name or password, the name
resolved first and every address public, the connection pinned to the address
checked, each redirect checked before it is followed. An answer is read up to
10 MiB within 20 seconds, and kept only if its bytes are a JPEG, PNG or WebP.

**When.** A podcast cover when a channel is subscribed, and on a refresh that
finds the feed naming a cover the server does not hold — a new address, one
whose last fetch failed, a file gone from the store, or a copy older than a
week; an unchanged address is otherwise not fetched again. A station image
once, when an account sets or changes it, and again only when the account
saves the station after a fetch that failed — at most ten an hour per account.
In both cases only after the write was accepted: a station or a channel
refused (a full list, a station that is not the account's) contacts nobody. Never at boot, never on a timer of
its own, and **never while anybody listens**: the image is served from the
server's artwork store, so the image's host sees the server, once, and no
listener — which is why the browser does not load it itself.

**What.** A plain `GET` with the server's User-Agent and nothing about who
asked or who listens.

**Kept.** The image, under `artwork/` in the data directory, named by the hash
of its bytes. A cover's address is shown to administrators only, as the feed's
is — a private feed's cover can carry its subscriber's token — and every other
account is given the hash alone. A station's image address is shown to the
account the station belongs to, and its image is served to that account alone.
Deleting the channel or the station releases the image, and the artwork sweep
removes it. No image address, and no part of an answer, is written to the log.

## The update check: download.waveflow.app

**Off until an administrator says yes**
([RFC-028](../rfcs/RFC-028-update-check.md)). Under the default
`WAVEFLOW_UPDATE_CHECK=ask`, the web client asks the first administrator who
signs in whether the server may check for new versions, and nothing is sent
before the answer is yes; it can be changed in Settings › Administration.
`WAVEFLOW_UPDATE_CHECK=on` turns it on without asking, `off` turns it off and
the question with it.

**What is sent.** `GET https://download.waveflow.app/server/stable.json` — or
`beta.json` on a pre-release — with the User-Agent every request carries,
`WaveFlowServer/<version>`. Nothing else: no instance identifier, no account,
no count of anything. The host sees the address the request comes from, as
any host contacted does. `WAVEFLOW_UPDATE_URL` names another folder.

**When.** Five seconds after boot, then once a day, and at once when an
administrator turns the check on. Never while it is off.

**Under which rules.** The outbound client's, above: no redirect, no proxy,
`https` (plain `http` only on a loopback address, for the test suite), and the
2 MiB API ceiling, with the whole request bounded by its timeout. The answer is
a manifest — the newest version, its tag, its page — refused unless it is
coherent, and its page is shown to administrators only, as a link.

**Kept.** In memory only; a restart asks again. **What it logs**: the version
read, or a one-word verdict (`unreachable`, `status`, `unreadable`, `invalid`),
never the address or the answer.

## Signing in through an identity provider (OIDC)

**Off until an operator sets `WAVEFLOW_OIDC_ISSUER`**
([RFC-031](../rfcs/RFC-031-oidc-sign-in.md)), and then the server contacts
the issuer and the addresses its discovery document names: the token, keys
and userinfo endpoints. Those may be on another host than the issuer's, under
`https`, as the provider chose; the server does not hold them to the issuer's
host. Which of them receives what is below: the token endpoint the client
secret, userinfo the access token, the keys endpoint nothing but the request.

**What is sent, and when.** Nothing at boot. The first sign-in fetches
`<issuer>/.well-known/openid-configuration`, refetched hourly while sign-ins
happen, and the keys it names, refetched at most once a minute when a token
names a key the server does not hold. Each sign-in then makes the token
request, which sends the code the provider issued, the PKCE verifier, the
redirect address and the client's id and secret (in `Authorization: Basic`,
or in the body with `client_secret_post`). It makes a userinfo request too,
with the access token the provider just gave, only when the discovery
document names a userinfo endpoint and the token answer carries an access
token. The browser,
not the server, goes to the provider's sign-in page.

**Under which rules.** The outbound client's, above, and `https` for every
address the discovery document names, `http` only when the issuer and the
address are both on a loopback host.

**Kept.** The issuer and the subject (`sub`) of each linked identity, in
`account_oidc_identity`, and for an invitation to link an account only the
SHA-256 of its secret, deleted when it is spent or replaced. Not the access token or any other claim,
and not the ID token, with one exception an operator turns on:
`WAVEFLOW_OIDC_END_SESSION=true` keeps the ID token of each web session the
provider opened, encrypted under the instance key, to name that session when
signing out of the provider too. It is deleted when the session is signed out
of or revoked, and within the hour after it expires. The
username claim becomes a new account's name, and the groups are read at
sign-in and dropped. **What it logs**: a
reason when a sign-in fails after the provider was reached, never a code, a
token, a claim or the secret.

## What the browser contacts

The embedded web client loads nothing from a third party: its fonts are
bundled, every API call is relative to the server, and artwork is served by the
server rather than linked from a provider. Its Content-Security-Policy holds it
to that (RFC-019 decision 2). Two exceptions, each deliberate:

- **Internet radio.** The browser plays a station straight from the station's
  own server, at the URL a user entered. That host sees the listener's address.
  Subsonic clients receive the same URLs and connect themselves. A station's
  image is not part of this: the server fetched it, and the browser reads it
  from the server.
- **Linking Last.fm**, above: a navigation the user starts.

**`/reference`**, the API reference page, was a third until RFC-023: it loaded
the Scalar viewer, unversioned, from `cdn.jsdelivr.net`. The viewer is now part
of the binary (`@scalar/api-reference` 1.73.1) and served by the server itself,
under a policy that admits scripts and connections from this origin only; its
fonts, telemetry, AI agent and publishing toolbar are switched off.
