# RFC-032 — Completing the library from MusicBrainz

- **Status**: Proposed
- **Implemented by**: step 1 (the settings, the client and the tables) in
  [#517](https://github.com/InstaZDLL/waveflow-server/pull/517); step 2 (the
  album pass as a preview, and the routes that enrol a library and read it) in
  [#537](https://github.com/InstaZDLL/waveflow-server/pull/537); step 3
  (applying a match and taking it back, the review page, the events) in
  [#539](https://github.com/InstaZDLL/waveflow-server/pull/539); step 5 (the
  credits of a track, kept beside the file's and shown in its properties),
  built ahead of step 4, in
  [#550](https://github.com/InstaZDLL/waveflow-server/pull/550); step 4 (covers
  from the Cover Art Archive) in
  [#556](https://github.com/InstaZDLL/waveflow-server/pull/556); step 6
  (artists compared and decided of one by one, on the server) in
  [#563](https://github.com/InstaZDLL/waveflow-server/pull/563), and their
  review in the web client in
  [#564](https://github.com/InstaZDLL/waveflow-server/pull/564), with what
  a batch and a retry are held to in
  [#565](https://github.com/InstaZDLL/waveflow-server/pull/565); step 7 (the
  release identifier `getAlbumInfo` answers) in
  [#566](https://github.com/InstaZDLL/waveflow-server/pull/566), whose client
  campaign is still to run. The pull requests are listed
  here as they land, in [the order of the work](#the-order-of-the-work). The
  *Status* field above never flips in this project; this line is the one that
  says what is running.
- **Date**: 2026-12-11
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-002](RFC-002-waveflow-server-v2.md),
  [RFC-007](RFC-007-library-event-stream.md) (a filled album or track travels
  in its `upsert`), [RFC-011](RFC-011-metadata-enrichment.md) (the outbound
  rules, adopted rather than restated), [RFC-016](RFC-016-audio-quality-analysis.md)
  (the shape of a background writer), [RFC-018](RFC-018-incremental-scan.md)
  (what a scan rewrites, and what it skips),
  [RFC-025](RFC-025-smart-playlists-and-podcasts.md) (the fetch of an image
  from another host)
- **Requires**: nothing new from `waveflow-core`. The pinned tag, v2.4.0,
  already carries everything decision 1 reuses, behind the core's
  `musicbrainz` feature, which this server does not enable today.
- **Closes**: [#500](https://github.com/InstaZDLL/waveflow-server/issues/500)

## Problem

An album with no genre, no year or no cover stays that way on this server unless
its files are retagged. The scan reads what the files say and nothing else, and
the one enrichment the server has (RFC-011) is about artist pages: biographies,
similar artists, portraits. It completes no album.

The desktop app does. Its enrichment engine pairs every album with a
MusicBrainz release, every track with a recording and every artist with a
MusicBrainz artist, and fills from them what the library is missing: genres,
original release dates, covers from the Cover Art Archive, and credits. It
never writes an audio file, it never overwrites a value the library already
has, and it applies a match on its own only when the evidence leaves no doubt.
The rules were measured by hand on real libraries before they were trusted.

A library served by this server has none of it, and neither has any client
reading that library — the web client, the desktop connected to the server, or
a Subsonic client. This RFC brings the engine to the server.

## What exists

### On the desktop

[The desktop's enrichment page](https://github.com/InstaZDLL/WaveFlow/blob/main/docs/features/enrichment.md)
is the reference, and what follows only restates the parts that constrain this
design.

- **A pass** refills what a scan emptied, then takes the albums with no
  decision (and the `no_match` ones older than thirty days), then the covers an
  earlier pass could not fetch, then the artists no matched album named. It
  stops between two albums, holds no transaction across a network wait, and
  parks while a scan runs.
- **An album** is first looked up by the release identifier its files carry,
  when a MusicBrainz tagger wrote one; otherwise searched by title and artist,
  up to three hits looked up with their tracklist, stopping at the first
  confident one.
- **Confident** means the titles agree at 0.90 or more, the artists at 0.90 or
  more, and every local track pairs confidently with a recording. A release the
  files name is confident as soon as every track pairs. Anything else scoring
  0.60 or more is a proposal; below, no match. On 180 albums sampled from two
  real libraries and checked by hand, the confident verdicts held no false
  positive.
- **What is filled**: at most three genres per album, the release group's most
  voted, on paired tracks with no genre; the release group's first release date
  and its year; the front cover at 500 pixels; credits as names, at most forty
  per track. An artist is never applied on its own — two bands are called
  Nirvana — and waits for the user with the disambiguation MusicBrainz gives.
- **Every write is conditional on the field being empty**, and each decision
  records what it filled, so Undo takes back exactly that. A value a scan or
  the user later writes is theirs, even when it equals the filled one.
- **The service's rules**: one request every 1.1 seconds for the whole process,
  a User-Agent naming the application and a way to reach it, retries on 429,
  502, 503 and 504 after `Retry-After`, and five failures in a row end the pass.

### In `waveflow-core` v2.4.0

The engine is split so its pieces can be reused, and the split is what makes
this RFC cheap.

| module | feature | what it is |
|---|---|---|
| `enrichment::matching` | none | is this release the local album: pure arithmetic, no network, no database |
| `metadata::album_match` | none | pairing local tracks with remote ones |
| `metadata::name_match` | none | the shared artist-name matcher |
| `metadata::musicbrainz` | `musicbrainz` | the client: search, lookup, pacing, retries |
| `metadata::coverartarchive` | `musicbrainz` | the cover client |
| `enrichment::resolve` | `musicbrainz` | search, lookup and verdict for an album or an artist |
| `enrichment::extract` | `musicbrainz` | what a matched release contributes: genres, dates, credits |
| `enrichment::tags` | `musicbrainz` | the release identifier a file carries |
| `enrichment::store` | `sqlite` | the decisions and the gap filling, **in the desktop's schema** |

`MusicBrainzClient::with_http` takes the caller's HTTP client, base address and
pacer, so a server can send through its own outbound client, name itself, and
point a test at a fake.

### On the server

- **The catalogue already holds the identifiers a tagger wrote.** The scan
  stores `track.musicbrainz_release_id`, `musicbrainz_recording_id` and
  `musicbrainz_artist_id`, and derives `album.musicbrainz_id` from its tracks
  after each scan. The desktop's tag path re-reads the first file of an album;
  here it is a column.
- **The album columns survive a scan.** The album upsert writes `year`,
  `artwork_hash`, `original_release_date` and `release_date` through
  `COALESCE(excluded.x, album.x)`: a value is replaced only by a file that names
  one.
- **The track's genres do not.** A changed file has its `track_genre` rows
  deleted and written again from its tags, and its `year` and `genre_display`
  rewritten. Corrections (`track_override`) survive because the scan reads them
  in the same transaction and applies them over the file's values
  (`storage/catalog/overrides.rs`).
- **Credits from tags** live in `track_credit`, rewritten from the file by each
  scan of it. The native API answers them as `contributors`; the web client's
  Properties did not show them until step 5, which lists them beside the
  MusicBrainz ones.
- **A background writer** already exists in the shape the desktop's engine
  has: the quality analysis (RFC-016), which waits out a scan, writes in short
  transactions under the writer gate, and wakes at boot and after a scan.
- **An image from another host** is fetched through
  `remote::portrait::fetch_followed`: each redirect followed by hand, every hop
  checked against the address policy and pinned, the size bounded.

## Decision 1 — the engine runs on the server, built from the core

The alternative is to let the desktop enrich and push its findings to the
server. RFC-011 decision 1 already answered it: only the server serves every
client, and an ingestion route is an authenticated write path with tenancy
questions of its own, built for one client. A library the desktop never opens
would stay as it is.

So the server runs the engine, and **the parts that decide are the core's,
called as they are**: `matching`, `resolve`, `extract`, `name_match`,
`album_match`. The thresholds of decision 5 are the core's constants, not
copies, so the server and the desktop cannot disagree about whether an album is
confident. A unit test feeds both the same release and the same local album and
holds the verdicts equal, as RFC-016 holds the quality detector to the
desktop's.

**`enrichment::store` is not reused.** It is written against the desktop's
schema — integer ids, one profile per database, its own tables — and the
server's is another: UUIDs, several libraries in one database, tenancy through
`library_member`. The storage of decision 8 is written here, and it is the bulk
of the work.

The server enables the core's `musicbrainz` feature. It adds a timer and nothing
else the binary does not already link: the client is `reqwest`, which the server
already carries.

## Decision 2 — off until an operator allows it and an owner asks for it

A pass sends the library's album titles and artist names to a third party, one
request a second, for as long as the library takes. The track lengths and
numbers the matcher weighs are compared here, against the release it got back,
and never sent. That is still the same promise RFC-011 decision 3 made about
artist lookups: **off by default, and off through an upgrade.**

Settings, in `src/config/`:

- `WAVEFLOW_MUSICBRAINZ` — the switch, `false` by default.
- `WAVEFLOW_MUSICBRAINZ_FIELDS` — which fields are filled, a comma-separated
  subset of `genres,dates,covers,credits`, all four by default. A field left out
  is never written, by a pass or by a review; the engine reads the setting
  before every album, which on a server means at boot, since settings do not
  change while it runs.
- `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS` — how long one request may take,
  15 by default, at most 120 (the bound the radio directory's timeout has, for
  the same reason).
- `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` — whether a confident match is applied
  without asking, `false` by default. Off, a confident album waits in the
  review like a doubtful one, marked confident, and one action accepts every
  confident album of a library. Decision 5 says why it starts off.

**It is its own switch, not a provider in `WAVEFLOW_METADATA_PROVIDERS`.** That
list orders sources for one question, an artist's page, asked when someone opens
it. This engine walks the whole library on its own. An operator who wants
biographies has not agreed to have every album title sent out, and the reverse.

**A library is enrolled by its owner.** The operator's switch allows the
feature on the instance; it does not decide which libraries send their
metadata. A library belongs to an account, and whether its titles go to a third
party is that account's call. A new column, `library.enrich`, **off by
default**, is turned on by an owner or a manager of the library, and only while
the operator's switch is on. An instance of one account pays one click for it.

Turning a library off, or the operator turning the switch off:

- **asks nothing more** about the library, from the next album on;
- **applies nothing more**, including a result already in flight: the switch is
  read again under the writer gate before anything is written (decision 4);
- **leaves what was filled** where it is, and **Undo available**, since undoing
  asks nothing of anyone. Accept and Run now are refused, because they would
  ask.

## Decision 3 — the service's rules, and this server's name

MusicBrainz serves a community and asks two things of a client. Both are kept,
by the core's client and by how the server builds it.

- **One request every 1.1 seconds, for the whole process.** One `Pacer` serves
  every library, every pass and every review action, and the Cover Art Archive
  shares it. A server holding twenty libraries enriches them at the same speed
  as one, taking their albums in turn (decision 4), never faster.
- **A User-Agent that names this server and a way to reach it**:
  `WaveFlowServer/<version> ( https://github.com/InstaZDLL/waveflow-server )`,
  the shape the radio directory already sends. The core's own agent names the
  desktop; the server builds its client through `with_http` so it does not
  claim to be the desktop.
- **The server's outbound client**, so no proxy is read from the environment
  and no redirect is followed (RFC-011 decision 9). MusicBrainz's API does not
  redirect; the covers do, and decision 7 deals with them.
- **Retries and the end of a pass**, as the core does them: 429, 502, 503 and
  504 retried after `Retry-After` or a doubling backoff, up to four attempts;
  five failures in a row end the pass; a refusal that belongs to the album
  (`400`, `413`, `414`, `422`, an answer too large) is recorded as no match;
  any other status stays a failure rather than marking the library unmatched.
- **The base address is a constant**, with a test seam like the radio
  directory's, so the integration tests run against a fake and the suite stays
  hermetic.

**One address, two clients.** A listener who runs the desktop at home against a
server in the same home leaves one address to MusicBrainz, and two engines each
pacing at 1.1 seconds ask twice as often as the service allows. Its limiter
then answers 503 and both back off, which the retries absorb, but the guide
says it plainly: enrich on one side.

## Decision 4 — a background writer, in the quality analysis's shape

The engine is the server's second background writer, built like the first.

- **When it wakes**: at boot, after every finished scan of a library, when an
  owner or a manager asks for a pass from the review page, and when the switch
  of decision 2 is turned on for a library. One pass at a time. A request made
  while one runs, or a scan that finishes meanwhile, is taken in after the album
  in hand: the pass reads again what is due and goes on from the next library.
  Waiting for its end would have a library enrolled today answered tomorrow.
- **It parks while any scan runs**, and starts no album until the scan is over.
- **It never holds the writer gate across a network wait.** Each album is
  resolved first, with no transaction open, then written in one short
  transaction under `db.writer_guard()`: the decision, the matches, and the
  fills of decision 6, together or not at all.
- **A result is bound to the album it compared.** Between the read and the
  write, a scan may add a track, move one to another album or change the
  release identifier the files name. So the pass reads the album with its
  **signature** — a hash of exactly what the matcher reads: the album's title
  and artist, and for each track its id, title, length, track and disc numbers
  and tagged release, with corrections applied. Under the gate, before writing,
  it checks again that the signature is the same, that the library is still
  enrolled and that the decision is in the state it read. If any has moved, the
  result is dropped unwritten and the album is taken again later. The
  signature is stored with the decision.
- **What a pass takes, in order**:
  1. the albums of enrolled libraries with no decision, then those whose
     signature no longer matches their decision's, then the `no_match` ones
     older than thirty days, since the catalogue grows;
  2. the covers an earlier pass could not fetch (decision 7);
  3. the artists no matched album named (decision 5).
- **What failed goes last.** An album whose last turn failed is asked about
  after every other album due, of every library, the one that failed the longest
  ago first. Five failures in a row end a pass, so anywhere else five albums
  that always fail would keep every pass from the same ones.
- **Libraries take turns.** Albums are taken one library after another, round
  robin, so a large library does not keep a small one waiting for hours behind
  a single pacer.
- **It stops when the server is asked to shut down**: nothing more is sent, the
  album in hand is left unrecorded, and the next start resumes where the
  decisions say it was.

**An album that changed after its decision is looked at again**, because a
signature that moved means the matcher would read something else. A track
added to an enriched album would otherwise never be paired. What changed
decides what is asked:

- an `applied` or `confident` album is resolved again against **its own
  release**, one request: still confident, its matches and fills extend to the
  tracks now there; no longer, it becomes `pending` with the reason shown, and
  its fills stay until someone accepts or undoes it. Two cases leave a
  `confident` album no release of its own to be held to, and it is then
  searched for as if new: its files now name another release, or MusicBrainz no
  longer has the one it was matched with;
- a `rejected` album is left alone until someone retries it: a pass that went on
  searching would propose what they refused as soon as a track moved;
- any other album is searched again, as if new, and one that still shows what an
  earlier match filled keeps that match when nothing is found.

What the matcher does not read does not move the signature: a rating, a play,
a lyric, a comment, a correction of a field it ignores.

The cost is named. An album costs one to six requests — the release its files
name, a phrase search, the same words as loose terms when the phrase finds
nothing, and up to three candidates looked up — and two or three in the usual
case, a cover one more. At the service's pace a library of ten thousand albums
takes most of a day, longer when retries push the pacer back. It runs once;
later passes take only what the scans added or changed.

## Decision 5 — what is applied on its own

The verdict is the core's (`resolve::verdict_for`), and so are its three
outcomes.

- **Confident** — applied at once when `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` is
  on, as decision 6 says; otherwise recorded as `confident`, waiting for an
  owner or a manager like a proposal.
- **Confident, but dated earlier** — when the files date the album from before
  the release group's first release, it waits as `pending` with that reason,
  whatever the setting. The files' year is the latest of the tracks', corrections
  included. An album nobody has decided on is compared again when that year comes
  to contradict its release, or no longer does; one that was accepted or refused
  stays as it is. The matcher does not read the year, and a file older
  than the record is of another record: a lone track of a 1999 album also sits,
  under the same title, on a compilation of 2000. A release the files name is
  not doubted over it. On the library measured below, this set aside six of 692
  confident albums, one of them matched with the wrong record.
- **Doubtful** — recorded as `pending`, waiting for an owner or a manager.
- **No match** — recorded, and asked again after thirty days.

**Applying on its own starts off.** The desktop's measurement found no false
positive in 114 confident albums, but on libraries that were mostly singles,
none of whose files carried a release identifier. Three cases it did not reach
are common on a server: albums whose files name their release, reissues and
editions beside their original, and albums of which only some tracks are here.
Until a pass has been sampled by hand on a real server library in those cases
(see [what is still open](#what-is-still-open) for where that stands), a
confident match is a
proposal with a better score, not a write.

**A release the files name skips the search.** When the album's tracks carry
one `musicbrainz_release_id`, which the scan already stores, that release is
looked up directly, and it is confident as soon as every local track pairs with
one of its recordings, whatever the title or the credit say — the core's rule.
Tracks naming two different releases are treated as naming none.

**An artist is never applied on its own.** Artists no matched album named are
searched by name; the best candidate waits as `pending` with its
disambiguation, kind and area, until someone accepts it. An artist a confident
album credits under exactly its local name is proposed with that evidence,
which the review shows, and a single action accepts every such artist of a
library at once.

## Decision 6 — fill the gaps, never overwrite, and survive the scan

**What is filled, and where.**

- **Genres**: at most three per album (the core's `top_genres`), on paired
  tracks with no genre at all, into `track_genre` and `genre_display`, so they
  show wherever genres already show — genre lists, the songs of a genre, smart
  playlist rules, the Subsonic `genre` attribute.
- **Dates**: the release group's first release date into
  `album.original_release_date` where it is empty, its year into `album.year`
  and into the paired tracks' `year` where empty. The original date, not the
  pressing's: a 2011 remaster of a 1991 album is a 1991 album.
- **Covers**: decision 7.
- **Credits**: into a table of their own, `musicbrainz_track_credit`, never into
  `track_credit`. The scan owns that table and rewrites it from the file;
  Properties reads both and labels where each credit came from. A session
  drummer is a name, not an artist of the library: no `artist` row is made, as
  on the desktop.

**A fill is a stored fallback, and what shows follows one rule**: the
correction, else the file's tag, else the fill. The fallback is kept whatever
shows, in `musicbrainz_album_fill` (year, original release date, cover) and
`musicbrainz_track_fill` (year, genres), each value beside a mark saying
whether **it is the one in the catalogue column** — which it is exactly when the
file had nothing there.

- **The scan writes the fallback where the file has nothing.** A changed file
  has its genres and year rewritten from its tags; where the tags have none,
  the scan writes the fallback in their place and sets the mark, in the same
  transaction, as it writes a correction back today. No pass and no network is
  needed, which is what the desktop's refill step does after the fact and this
  server does in place. A file the incremental scan skips is not rewritten, so
  what it shows stays.
- **A tag always takes the column and clears the mark**, even when it equals
  the fallback. From then on the value is the file's. The album upsert does the
  same for an album's year, date and cover when a file names them.
- **A correction applies over the column**, fallback or tag, as over any file
  value, and removing it recomputes what shows from the tag and then the
  fallback — including a track's genres, which the correction path rewrites.
- **Undo** deletes the fallback, empties only the columns whose mark is set,
  recomputes what shows, and marks the decision `rejected` so no pass applies
  it again. It never removes a value a file supplied in the meantime, because
  that value cleared the mark.
- **Retry on an applied album undoes it first**, then forgets the decision, so
  no fill is left behind without the decision that explains it.

Two tests hold this down before anything is applied on its own: removing a
correction brings the fill back, and Undo leaves alone a tag that appeared
after the fill, even one equal to it.

- **A track that leaves the album leaves its fill.** A file retagged into another
  album is another album's, and what was said of the first is not said of it.
  The album it left is then due, so a file that comes back is filled again.
- **An album keeps a tag's value after the tag is gone**, fill or no fill: its
  columns have always been written through `COALESCE`, and nothing says which file
  gave one. The track's year and genres do go back to the fill.
- **Narrowing `WAVEFLOW_MUSICBRAINZ_FIELDS` takes nothing back**: a field left
  out is written nowhere new, and what it gave stays until someone undoes it.
- **A fill names a genre as the library already does**, and renames none: the
  core writes "Hip Hop", and a library whose files say "hip hop" keeps that.

A genre a member deletes through a correction stays deleted: the correction is
an empty list, which wins. That differs from the desktop, where a deleted genre
comes back on the next pass, and it is the server's correction model doing what
it was built for.

## Decision 7 — covers from the Cover Art Archive

The release's front cover at 500 pixels, or the release group's when the
pressing has none, for an album with no cover. The archive answers with a
redirect to `archive.org`, which the outbound client of decision 3 does not
follow, so the image is fetched through `remote::portrait::fetch_followed`:

- **https only**, each redirect followed by hand, at most the hops it allows;
- **every hop's host on an allowlist** — `coverartarchive.org`, `archive.org`
  and its subdomains — and the address it resolves to checked against the
  address policy and pinned for the connection;
- **an image of a format the artwork store knows**, under a size ceiling, then
  stored like any other cover, with `artwork.source = 'coverartarchive'`.

It is governed by the `covers` field of decision 2, not by
`WAVEFLOW_REMOTE_ARTWORK`: that setting is about addresses a member types or a
feed names, and this host is a constant.

A cover found later in the files wins, through the album upsert's `COALESCE`,
and drops the fill (decision 6). A cover a pass could not fetch is asked for
again by the next pass while the release says it has one.

## Decision 8 — where it lives

Every table is per library and cascades with the album, track or artist it is
about; nothing is instance-wide. The same album in two libraries is two rows and
two decisions, because it is two albums to this schema — tenancy says so, and
the cost is one lookup more every thirty days.

| table | key | what it holds |
|---|---|---|
| `musicbrainz_album_decision` | `album_id` | state (`applied`, `confident`, `pending`, `rejected`, `no_match`), the album's signature when it was compared, the release and release group identifiers, the score, what the review shows of the release (title, credit, track count, the edition's date and the record's first one, country, genres), whether the files named it, the cover's state, why it is pending again when it is, when and by whom it was decided |
| `musicbrainz_track_match` | `track_id` | the recording paired with the track, and the pairing's score |
| `musicbrainz_album_fill` | `album_id` | the fallback year, original release date and cover hash, each with whether it is the value in the catalogue |
| `musicbrainz_track_fill` | `track_id` | the fallback year and genres, each with whether it is the value in the catalogue |
| `musicbrainz_track_credit` | `(track_id, role, position)` | the credits, as names. `position` counts across the roles of a track, so the order MusicBrainz lists them in is the order they are read back in. Each row names the release it was read from, so that a track whose file was away while its album was matched with another keeps none of the first one's |
| `musicbrainz_artist_decision` | `artist_id` | state (`pending`, `accepted`, `rejected`), the artist identifier and the facts shown: kind, area, active years, disambiguation, genres |

**Identity does not move.** Album and artist ids are derived from tags
(`WAVEFLOW_PID_*`), and nothing here is a tag: the engine writes no column the
identity engine reads, and a match never changes an id. A change of identity
spec re-identifies albums and, as with favourites, their decisions go with the
rows they were about; the next pass matches the new rows again.

**`album.musicbrainz_id` is not written.** The scan derives it from the files
after every scan and would erase it. A reader that wants the release of a
matched album reads the decision (decision 10).

## Decision 9 — who

- **Every member** sees what was filled, wherever those fields already show.
- **Owners and managers** of a library review its decisions, undo them, ask for
  a pass and turn the library on or off — `may_write_metadata`, the roles
  that already correct a track or decide a credit. A listener asking is answered as a
  stranger is: `404`, as everything here.
- **The operator** owns the switch and the fields. No account can turn the
  engine on for the instance.

## Decision 10 — the surface

**The native API**, under `/api/v2/libraries/{library_id}/enrichment`, each
route in the OpenAPI document:

- `GET` — the status: whether the engine is on for the instance and for this
  library, which fields, whether a pass is running, and the count of decisions
  in each state.
- `PATCH` — `{"enabled": bool}`, decision 2's library switch, refused while
  the operator's switch is off.
- `POST /run` — ask for a pass.
- `GET /albums?state=…` and `GET /artists?state=…` — the decisions, paged, the
  most recent first.
- `POST /albums/{album_id}/accept`, `/reject`, `/undo`, `/retry`, and the same
  for artists, plus `POST /artists/accept-credited`. **Accept looks the release
  or the artist up again** before applying it, so nothing stale is written; it
  takes the pacer's next slot ahead of the running pass, names the release that
  was shown so that no other is applied in its place, as Reject and Undo do, and answers `503` when
  MusicBrainz cannot be reached. `POST /albums/accept-confident` accepts
  every `confident` album of the library. Undo works with the library off;
  Accept, Run now, Retry and the bulk accepts do not. Retry undoes an applied
  album first, then forgets the decision so the next pass looks again.
  **The bulk accept is the pass's work**: at a request every 1.1 seconds a
  thousand albums take twenty minutes, so it answers `202`, the decisions keep
  who asked, and the pass looks each up and applies it, ahead of everything else
  due and across a restart. It applies the release that was accepted and no
  other, only if it is still confident, and a library taken out forgets what was
  left. It leaves out an album decided since they were counted: the status
  dates the latest confident one, and the request sends that date back.

A track's credits gain the MusicBrainz ones, labelled with their source, in the
response Properties already reads. An artist's detail gains its accepted facts,
in the `enrichment` object RFC-011 decision 11 gave it, with the source named.

**Library events.** An album or a track whose filled fields changed — applied,
undone, a cover fetched — is announced as an `upsert` on the library's event
stream (RFC-007), so the desktop mirroring the library re-reads it rather than
showing yesterday's album.

**The Subsonic façade** changes no element and no attribute: the genres, years
and covers fill fields it already emits. One value is new: `getAlbumInfo` and
`getAlbumInfo2` answer the release identifier of an applied decision when the
files name none. That is observable wire behaviour on a frozen contract, of the
kind RFC-011 decision 10 describes, and the compatibility matrix is re-run on
those methods before the next tag.

## Decision 11 — the web client

- **A review page**, under Maintenance beside the quality page, for owners and
  managers: the library's switch, the status, Run now, and four tabs — albums
  waiting, applied albums, artists waiting and accepted, and what was rejected.
  An album is shown beside the release it was matched with, an artist beside
  the MusicBrainz artist and its disambiguation; both link to their MusicBrainz
  page, which opens in a new tab and is the one outbound link the page makes.
- **Properties** shows the MusicBrainz credits under their own heading.
- **The artist page** shows the accepted facts.

There is no tag workshop: writing identifiers into files is out of scope by the
server's own rule.

## Decision 12 — what this RFC does not do

- **No file is written.** Audio files are read-only on this server.
- **No artist row is created** for a credited name.
- **No value is overwritten**, from a file or from a member.
- **No artist is applied on its own.**
- **No catalogue column the scan derives is written**: not `album.musicbrainz_id`,
  not the track identifiers.
- **Nothing is shared between libraries**, and nothing is asked about a library
  its owner has not enrolled.
- **No prefill at scan time** in the request path: the scan never waits on the
  network, and no answer to a client does.

## What this RFC changes elsewhere

- **`Cargo.toml`** — the core's `musicbrainz` feature.
- **`storage/catalog/apply.rs` and `overrides.rs`** — the scan reads the fills
  as it reads corrections, writes back what the file lacks and drops what it
  covers (decision 6).
- **`docs/guides/privacy.md`** — what is sent to MusicBrainz and the Cover Art
  Archive, and when.
- **`docs/guides/operations.md`** — the settings, the pace, the duration of a
  first pass, and the advice to enrich on one side only.
- **`docs/guides/api-v2-guide.md`** — the routes of decision 10.
- **`docs/compatibility/subsonic-compatibility.md`** — `getAlbumInfo` and
  `getAlbumInfo2`, measured again.

## The order of the work

Each step is one pull request, and each leaves the server working.

1. **The settings, the client and the tables**: the core feature, decision 2's
   settings and library column, decision 3's client against a fake, decision
   8's migration. Nothing runs yet.
2. **The album pass, as a preview**: decision 4's writer with its signatures,
   decision 5's verdicts, recorded and never applied, and the routes that read
   them. The test that holds the server's verdict to the core's lands here.
   This is the step that is run on a real server library and sampled by hand.
3. **Applying, and taking it back**: the genres and dates of decision 6 with
   the scan's part of it, Accept, Undo and Retry, the review page for albums,
   and the library events (RFC-007) for every album and track a write changes.
   Nothing is written to the catalogue before the desktop mirroring it can see
   it and a manager can undo it. `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` exists from
   here and stays off.
4. **Covers** (decision 7).
5. **Credits**: the table, the field, Properties. An album applied before
   this step is given its credits by the pass, from the release it was matched
   with and the pairs recorded then, without being weighed again.
6. **Artists**: the search, the review, the facts on the artist page.
7. **The Subsonic release identifier**, and the compatibility campaign on it.

## What is still open

- **Credits given at the level of the release.** A producer MusicBrainz
  credits on the release as a whole, and not on each of its recordings, is not
  kept: the core reads the relationships of a recording and of its work, and
  its `Release` carries none of its own. Step 5 keeps what the core extracts.
  Reading the release's would be a change to the core first.

- **A shared cache of releases.** Two libraries holding the same album look it
  up twice. A cache keyed by release identifier would be instance-wide and
  public, as RFC-011's artist cache is, and is deliberately not taken until a
  server with many overlapping libraries shows the cost.
- **The default of auto-apply.** Step 2's preview was run on a server library of
  1,082 albums, 962 of them of a single track, and sampled by hand on
  2026-12-17. 692 were confident, 130 pending and 260 without a match. Of 93
  confident ones drawn at random, in strata by reissue and by how much of the
  album is here, none was found wrong, which leaves the true rate under about 6%
  at 95% confidence; every one of ten without a match was rightly so; of twenty
  pending, sixteen were right, three were the right record in another edition
  and one was wrong. The sample does not say the rate is zero: going through the
  fourteen whose year contradicts the files found one matched with a compilation
  of the same title, which a reader of the titles alone had passed, and decision
  5 now holds such an album back. Two of the three cases this aimed at are
  answered, reissues and albums only partly here. **The third is not**: one album
  of that library named its release in its files. Until a tagged library has been
  measured, `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` stays off.
