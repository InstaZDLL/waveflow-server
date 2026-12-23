# Subsonic and OpenSubsonic integration guide

WaveFlow exposes a tested Subsonic 1.16.1 façade for existing music clients.
This guide covers server configuration, authentication, wire formats and the
implemented method surface. The frozen compatibility decisions live in
[RFC-002](../rfcs/RFC-002-waveflow-server-v2.md), and real-client results are in
[subsonic-compatibility.md](../compatibility/subsonic-compatibility.md).

## Client configuration

Enter the server origin as the server URL:

```text
https://music.example.com
```

Most clients append `/rest/<method>` themselves. Do not enter `/api/v2`, and
only append `/rest` when a particular client explicitly asks for an API path.

Use the WaveFlow username plus its **dedicated Subsonic password**. The web
password is deliberately not accepted by `/rest`. An administrator creates or
rotates the credential with either:

```powershell
$env:WAVEFLOW_SUBSONIC_PASSWORD = "a-different-app-password"
cargo run -- credential set --actor admin --username listener
```

or `PUT /api/v2/admin/users/{username}/subsonic-credential` as documented in
[the native API guide](api-v2-guide.md). Both paths print or return an API key
exactly once.

The CLI writes the key to standard output by itself, with everything else it
says on standard error, so a redirection captures the key and nothing more —
into a file created closed first, since redirecting into an existing one
truncates it without changing who may read it. `install -m 600 /dev/null key`
does that in a POSIX shell; the native API guide gives the PowerShell form,
which the example above would need.

WaveFlow has been validated with Symfonium, Feishin, DSub, Substreamer and
Juliet. See the compatibility matrix for exact versions and exercised features.

## Request shape

Both route forms are accepted:

```text
/rest/ping
/rest/ping.view
```

Requests may use GET query parameters or
`application/x-www-form-urlencoded` POST bodies. XML is the default; add
`f=json` for JSON. Include the normal client identification parameters for
maximum third-party compatibility:

```text
v=1.16.1
c=my-client
```

Example JSON ping using form POST:

```bash
curl -X POST https://music.example.com/rest/ping.view \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "apiKey=SUBSONIC_API_KEY" \
  --data-urlencode "v=1.16.1" \
  --data-urlencode "c=my-client" \
  --data-urlencode "f=json"
```

Successful JSON is wrapped in `subsonic-response`:

```json
{
  "subsonic-response": {
    "status": "ok",
    "version": "1.16.1",
    "type": "waveflow",
    "serverVersion": "...",
    "openSubsonic": true
  }
}
```

XML uses the standard Subsonic response root and namespace. JSON collection
fields remain arrays even when empty or containing a single item.

## Authentication

WaveFlow accepts three authentication modes.

### API key

```text
apiKey=SUBSONIC_API_KEY
```

The key identifies the account, so `u` is not required. This is the preferred
mode for a client that implements the OpenSubsonic `apiKeyAuthentication`
extension.

### Token and salt

```text
u=listener
s=RANDOM_SALT
t=md5(subsonic_password + salt)
```

The MD5 construction is required by the legacy protocol and protects the
dedicated password from being sent directly. Use a fresh unpredictable salt
per authentication attempt.

### Password compatibility

```text
u=listener&p=a-different-app-password
```

WaveFlow also accepts `p=enc:<hexadecimal UTF-8 password bytes>`. This is only
wire compatibility, not encryption. Use HTTPS for every authentication mode.

Authentication failures use Subsonic error code `40` without distinguishing an
unknown, disabled or incorrectly authenticated user. Repeated failures are rate
limited and reported with that same code, so a throttled client sees exactly
what a wrong password produces. WaveFlow request tracing records only the path, never credentials or
query parameters; clients should still prefer form POST so their own URL logs
do not retain secrets.

## Common examples

The examples use `apiKey` for brevity. Replace it with `u/t/s` or `u/p` when
required by the client.

List music folders:

```bash
curl -X POST https://music.example.com/rest/getMusicFolders.view \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "apiKey=SUBSONIC_API_KEY" \
  --data-urlencode "v=1.16.1" \
  --data-urlencode "c=my-client" \
  --data-urlencode "f=json"
```

Search with independent page controls:

```bash
curl -X POST https://music.example.com/rest/search3.view \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "apiKey=SUBSONIC_API_KEY" \
  --data-urlencode "v=1.16.1" \
  --data-urlencode "c=my-client" \
  --data-urlencode "f=json" \
  --data-urlencode "query=bjork" \
  --data-urlencode "artistCount=20" \
  --data-urlencode "artistOffset=0" \
  --data-urlencode "albumCount=20" \
  --data-urlencode "albumOffset=0" \
  --data-urlencode "songCount=100" \
  --data-urlencode "songOffset=0"
```

The literal query `""` is match-all for full catalogue pagination. Counts are
capped at 500. Repeated `musicFolderId` parameters select the union of visible
libraries; inaccessible IDs never expose foreign catalogue data.

Create a playlist while preserving repeated track order:

```bash
curl -X POST https://music.example.com/rest/createPlaylist.view \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "apiKey=SUBSONIC_API_KEY" \
  --data-urlencode "v=1.16.1" \
  --data-urlencode "c=my-client" \
  --data-urlencode "f=json" \
  --data-urlencode "name=Road trip" \
  --data-urlencode "songId=FIRST_TRACK_UUID" \
  --data-urlencode "songId=SECOND_TRACK_UUID"
```

Read synchronized lyrics by stable track UUID:

```bash
curl -X POST https://music.example.com/rest/getLyricsBySongId.view \
  -H "Content-Type: application/x-www-form-urlencoded" \
  --data-urlencode "apiKey=SUBSONIC_API_KEY" \
  --data-urlencode "v=1.16.1" \
  --data-urlencode "c=my-client" \
  --data-urlencode "f=json" \
  --data-urlencode "id=TRACK_UUID"
```

WaveFlow returns embedded text and `.lrc`/`.txt` sidecars. A sidecar need not
be UTF-8: a byte-order mark names its encoding, and otherwise one such as
GB18030, Big5, Shift_JIS or a Windows code page is recognised from the bytes.
LRC timestamps are milliseconds. The legacy `getLyrics` exact artist/title lookup is also
implemented.

Stream an original with a byte range:

```bash
curl "https://music.example.com/rest/stream.view?apiKey=SUBSONIC_API_KEY&v=1.16.1&c=my-client&id=TRACK_UUID" \
  -H "Range: bytes=0-1048575" \
  --output part.bin
```

Request a transcode and temporal seek:

```bash
curl "https://music.example.com/rest/stream.view?apiKey=SUBSONIC_API_KEY&v=1.16.1&c=my-client&id=TRACK_UUID&format=opus&maxBitRate=96&timeOffset=30" \
  --output track.ogg
```

Valid explicit formats are `raw`, `mp3` and `opus`; `ogg` is accepted as an
alias for Opus. `timeOffset` is in seconds.
Without an explicit format, `maxBitRate` is a ceiling: WaveFlow keeps the
original when its known bitrate fits and otherwise transcodes to MP3. Original
and completed cached responses support Range; live transcodes are chunked.

A request that names neither a format nor a positive `maxBitRate` is what the
account's transcoding profile applies to, if it set one
([RFC-027](../rfcs/RFC-027-transcoding-profiles.md)): a row for this client's `c`,
compared without ASCII case, or else the account's default. A source at or under
the profile's bit rate stays the original. The `Content-Type` names what was sent.
A client that seeks by byte range may fail to seek in a live transcode; a row of
`raw` for its name keeps it on the original.

## Implemented methods

Only the following methods are dispatched. Unknown methods answer HTTP `200`
with Subsonic error code `0`, like every other protocol failure.

| Group | Methods | Notes |
|---|---|---|
| System | `ping`, `getLicense`, `getOpenSubsonicExtensions`, `tokenInfo` | Extensions are listed below. `tokenInfo` returns the username the presented credential resolves to. |
| Catalogue roots | `getMusicFolders`, `getIndexes`, `getArtists`, `getArtist`, `getAlbum`, `getSong`, `getGenres`, `getMusicDirectory` | IDs and `musicFolderId` values are UUIDs. |
| Artist information | `getArtistInfo`, `getArtistInfo2` | Validate tenant access, then answer from the metadata cache: `biography` and the `similarArtist` entries the caller can see (at most `count`, default 20). The empty container when no provider is configured, which is the default, and on the first visit to an artist, which schedules the lookup. No image URLs; `includeNotPresent` is not honoured. |
| Album information | `getAlbumInfo`, `getAlbumInfo2` | Validate tenant access and return the release identifier when the album has one, from its files or else from an applied MusicBrainz match; notes are not enriched. |
| Album discovery | `getAlbumList`, `getAlbumList2`, `getRandomSongs`, `getSongsByGenre` | Both legacy and ID3 album-list containers are supported. |
| Search | `search3`, `search2` | Independent artist, album and song pagination. `search2` is the same payload in the `searchResult2` container. |
| Playlists | `getPlaylists`, `getPlaylist`, `createPlaylist`, `updatePlaylist`, `deletePlaylist` | Shared with native/web user data. A playlist may hold a track more than once. `getPlaylists` lists the caller's playlists, then every other account's public ones under their real `owner`, read through the caller's libraries; only the owner may change one (RFC-020). Smart playlists are listed after them, read-only, with `readonly` true and, once evaluated for the caller, `validUntil`; naming one in a write answers error 70. |
| Media | `stream`, `download`, `getCoverArt` | Tenant-authorized streaming and artwork. |
| Lyrics | `getLyrics`, `getLyricsBySongId` | OpenSubsonic `songLyrics` v1 plus legacy lookup. |
| Favorites and ratings | `star`, `unstar`, `getStarred2`, `getStarred`, `setRating` | Track, album and artist IDs are tenant scoped. `getStarred` is the same payload in the `starred` container. |
| Activity and queue | `scrobble`, `getNowPlaying`, `getPlayQueue`, `savePlayQueue` | Queue order and duplicate tracks are preserved. Before anything is saved, `getPlayQueue` answers the bare envelope with **no `playQueue` element**, as the reference does: the schema requires `username`, `changed` and `changedBy` on it, and a queue that was never written has none of them. |
| Shares | `getShares`, `createShare`, `updateShare`, `deleteShare` | Every share these methods answer carries its `url`, derived again from the instance key for its owner. `createShare` takes track and album IDs; an album is expanded into its available tracks in album order. |
| Users | `getUser`, `getUsers`, `createUser`, `updateUser`, `deleteUser`, `changePassword` | Administrative methods require an admin account. `changePassword` changes only the Subsonic credential. |
| Library maintenance | `startScan`, `getScanStatus` | Rescans every library the account owns or manages and reports progress. |
| Bookmarks | `getBookmarks`, `createBookmark`, `deleteBookmark` | One position per account and track; setting it again moves it. |
| Internet radio | `getInternetRadioStations`, `createInternetRadioStation`, `updateInternetRadioStation`, `deleteInternetRadioStation` | One list **per account**, where the reference server keeps a global one. The three writes answer the bare envelope. `homePageUrl` is returned with a capital `P` and set with `homepageUrl`, as the specification spells them. An address must be absolute `http` or `https`; the server stores it and never connects to it. `homepageUrl=` with no value clears the page rather than failing. |
| Compatibility | `getTopSongs`, `getSimilarSongs`, `getSimilarSongs2` | `getTopSongs` answers the artist's most played tracks from this account's history. The other two take an artist, album or song id (`getSimilarSongs2` documents only an artist id, and accepts all three), resolved first (error 70 when the caller cannot reach it), and answer a random draw of at most `count` (default 50) from the artist's tracks and their visible neighbours', read from the metadata cache. The draw takes turns across artists, one track each, so an artist with many tracks does not fill the answer. The standard empty container when no provider is configured, which is the default. |
| Podcasts | `getPodcasts`, `getNewestPodcasts`, `getPodcastEpisode`, `refreshPodcasts`, `createPodcastChannel`, `deletePodcastChannel`, `deletePodcastEpisode`, `downloadPodcastEpisode` | One list per instance: every account reads the channels and plays what is stored. Subscribing, refreshing, downloading and deleting need `podcastRole` — the operator's `WAVEFLOW_PODCASTS` switch on and an administrator account — and answer error 50 otherwise. |
| Missing data | `getAvatar` | No avatars are stored, so it answers error code 70. |

### Removed tracks and albums

A track whose file is gone is not found, to reads and writes alike: `star`,
`unstar`, `setRating`, `scrobble`, `createBookmark` and `deleteBookmark` on it
answer error code 70 and write nothing. An album whose files all went is not
found anywhere in the catalogue either, and `star`, `unstar` and `setRating` on
it answer 70 the same way. What was written before the files went is not
deleted: the star, the rating and the bookmark come back with the files, under
the same identifier.

`savePlayQueue` is the one exception: it saves the queue **without** the
tracks that went, and if the current track is one of them, drops it and the
position. An identifier that was never a track is still refused with 70, and
the stored queue is left as it was.

### Genres

`getGenres` folds spelling variants onto one row: case, punctuation and
spacing are normalised, so "Hip-Hop", "hip hop" and "HIP  HOP" are one
genre with one count. `getSongsByGenre`, `getRandomSongs?genre=` and
`getAlbumList2?type=byGenre` match the same way, so any spelling of a genre
returns everything in it. Until this release the two song methods compared
the raw display string with an ASCII case fold, so asking for a genre
`getGenres` had just listed could return a fraction of its tracks, or none.

### Bookmarks

`createBookmark` takes `id` (a track) and `position` in milliseconds, plus an
optional `comment`. There is one bookmark per account and track — it answers
"where did I stop in this file" — so calling it again moves the existing one
and omitting `comment` clears it. `deleteBookmark` takes `id` and succeeds
whether or not a bookmark was there.

`getBookmarks` returns each one with `position`, `username`, `created`,
`changed`, an optional `comment` and an `entry` holding the full media item,
which additionally carries `bookmarkPosition`. A bookmark on a track that has
become unavailable, or in a library the account has lost, stops being listed
rather than being returned pointing at nothing.

Bookmarks are user data like favorites and ratings, so they reach
`/api/v2/sync/changes` under the `bookmark` entity type and the bootstrap
`/api/v2/sync/snapshot`.

### Rescanning

`startScan` takes no library parameter — it rescans every library the
authenticated account may scan, and answers with the same `scanStatus`
element `getScanStatus` returns, so a client that only calls `startScan`
still learns the state:

```xml
<scanStatus scanning="true" count="1234"/>
```

`count` is the number of available tracks **this account** can reach, not
what the instance holds. `scanning` is true while any of those libraries has
a queued or running job. Scans are asynchronous: a `scanning="false"`
immediately after `startScan` means the work finished, not that it never
started. The equivalents are `POST /api/v2/libraries/{library_id}/scans`,
which scans one library, and `GET /api/v2/scans/{scan_id}` with its
server-sent progress stream.

Being a member of a library is not enough to rescan it. A scan walks the
owner's files and takes the instance's write lock, so it is reserved to the
`owner` and `manager` roles; a `listener` reads the catalogue only. Libraries
the account may only listen to are skipped, not refused: `startScan` names no
library, so an account whose every library is read-only queues nothing and
still answers `ok`, and `count` keeps reporting what that account can reach.
The per-library native route, which does name one, answers `404` — the same
answer a library that does not exist gets.

### OpenSubsonic fields on media items

Songs carry `mediaType`, `isVideo`, `samplingRate`, `channelCount`, `bitDepth`,
`playCount`, `displayArtist`, `artists[]`, `albumArtists[]`,
`displayAlbumArtist`, `contributors[]`, `displayComposer`, `genres[]`,
`musicBrainzId`, `bpm`, `sortName`, `comment`, `isrc[]`, `moods[]`,
`explicitStatus` and `replayGain`; albums add `isCompilation`, `playCount`,
`displayArtist`, `sortName`, `artists[]` and `genres[]`; artists add `sortName`
and `roles[]`. Both songs
and albums carry `played` when they have been played.

None of this reaches a client named in `WAVEFLOW_SUBSONIC_LEGACY_CLIENTS`
(`DSub` by default, compared exactly with its `c` parameter, case included):
it is answered in plain Subsonic 1.16.1, without the fields OpenSubsonic added
to existing elements, and its XML is sent as `text/xml` rather than
`application/xml`, errors included. The envelope still carries `openSubsonic`
true, and the methods only OpenSubsonic defines still answer.
See [operations](operations.md#older-subsonic-clients).

`albumArtists[]` and `displayAlbumArtist` are the **album's** credit, not the
track's: a guest appearance names the guest in `artists[]`, while the album still
belongs under the album artist. An album's `artists[]` is the album's own credit
— the artists it is credited to — while its `genres[]` are the union of its
available tracks', folded on the canonical name, so an album spelling "Hip-Hop"
on some tracks and "Hip Hop" on others reports one genre.

`contributors[]` names everyone else the file credits: composer, lyricist,
conductor, arranger, producer, director, engineer, mixer, remixer, DJ mixer and
performer. Each entry is the role, the instrument when a performer names one
(`subRole`), and an artist reference. `displayComposer` is the composers joined
with `•`. `roles[]` on an artist is the capacities it is credited in anywhere in
the catalogue. All three are ordered deterministically, so two responses for one
record are byte-identical.

An artist credited in no album — a composer, say — is reachable by identifier
and by search, but `getArtists` and `getIndexes` list only the artists an album
is credited to. `getIndexes` also answers the tracks that belong to no album,
as root `child` elements — the files at the root of the folder view — up to
2,000 of them; `getArtists`, whose schema has no `child`, stays artists only.

What WaveFlow does not implement is absent rather than empty, which under the
presence rule is what says so: `moods[]`, `explicitStatus`,
`originalReleaseDate`, `releaseDate`, `releaseTypes[]`, `recordLabels[]` and
`discTitles[]` on an album. Those need album columns the schema does not have.

`sortName` on an album and an artist is no longer among them, and neither are
`contributors[]`, `displayComposer` or `roles[]`: every credit a file names is
stored under the role it names it under, so a composer, a producer or a
performer is an artist row like any other.

These follow the OpenSubsonic presence rule: a supported field is present even
when WaveFlow has no value for it, so an untagged track answers `samplingRate=0`,
`displayArtist=""` and an empty `genres` array. **Do not read an absent field as
an empty one** — absence means the field is not implemented at all. `explicitStatus` is normalised to `explicit` or `clean`; a tag that says "no
advisory" is not a claim that the work is clean, so it sends the empty value.

`musicBrainzId` means a different entity on each item, which is why it is not
the same value everywhere. On a song it is the MusicBrainz **recording**
identifier — the performance. On an `album` it is the **release**, and on an
`artist` the **artist**; both are also under the presence rule, so an untagged
album answers `musicBrainzId=""`. The release and artist identifiers are never
sent at track level, where they would name a different entity.

An album's identifier is derived, not read from one file. Tracks of one album
routinely disagree — a library assembled over years holds files tagged against
different releases of the same record — so the album takes the identifier most
of its available tracks agree on, recomputed at the end of every scan. Ties fall
to the earliest disc and track, so two scans of unchanged files answer the same
thing. An artist takes the identifier from the tracks it is the *first* credit
of, because the tag is one value on a file that may credit several artists.

`getAlbumInfo` and `getAlbumInfo2` carry that release identifier as their
`musicBrainzId` element. They remain otherwise empty: album notes are not
enriched, so there are no notes and no images. Being a classic Subsonic
response rather than an OpenSubsonic one, the element is omitted when the album
has no identifier instead of being sent empty.

These two methods are also the one place where the façade answers a release the
files do not name. When a library is enriched from MusicBrainz (RFC-032) and an
album's match has been applied, they answer that release for an album whose
files name none. The files come first: an album they identify answers their
identifier whatever was applied. A match that waits for a manager, one applied
once and waiting again included, or one that was refused or undone, answers
nothing. The `musicBrainzId` attribute of
`album` is not touched and stays what the files say, empty included.

Browsing entries are the exception. `getMusicDirectory` renders artists and
albums as `child` elements, and on a `child` the specification defines
`musicBrainzId` as the recording id; a folder standing for an artist or a
release has no recording, so the field is dropped there rather than carrying a
different identifier under that name. Read album and artist identifiers from
`getAlbum`, `getArtist`, `getAlbumList2`, `getArtists` and `search3`.

`replayGain` is an object whose *members* are omitted when unknown, on the
specification's instruction; the object itself is always present, so an untagged
track answers an empty one. `isrc` is an array, repeated `<isrc>` elements in
XML. Both are filled by a scan: a library indexed before this release reports
these fields supported and empty until it is rescanned, which is exactly what the
presence rule means and needs no client change.

`played` is the one exception: it is sent only once the item has been played,
because its empty value would be an empty string rather than a timestamp.
`playCount` is always present and signals the same support.

`artists[]` is every credited artist in tag order, each with `id` and `name`;
`artist` and `artistId` remain the display string and the primary credit.
`genres[]` is the split, deduplicated genre list ordered by name, while `genre`
remains the raw tag string. In XML both are repeated child elements
(`<artists id="..." name="..."/>`, `<genres name="..."/>`); in JSON both are
arrays, `[]` when empty.

Album-list types are `random`, `newest`, `highest`, `frequent`, `recent`,
`starred`, `alphabeticalByName`, `alphabeticalByArtist`, `byYear` and `byGenre`.
Non-random results use stable title/UUID tie-breaking. `byGenre` matches the
canonical genre name, folding case, punctuation and spacing, so `Hip-Hop` and
`hip hop` select the same albums; it requires `genre` and answers error code 10
without it, rather than returning the catalogue unfiltered. A reversed
`fromYear`/`toYear` pair returns the range in descending order. `size=0` answers with an empty container. All ten
types are ordered and paged in SQL; the same vocabulary is available natively as
`GET /api/v2/albums?sort=`.

Repeated parameters such as `songId`, `songIdToAdd`, `songIndexToRemove`,
`musicFolderId`, scrobble `id`/`time`, queue `id` and share IDs retain wire
order. Playlist removals are applied from the highest index downward before
additions. A `songIndexToRemove` is a position in the list `getPlaylist`
answers, which leaves out the tracks the account cannot currently read; those
entries are kept rather than shifting the index onto a neighbour.

## Advertised OpenSubsonic extensions

`getOpenSubsonicExtensions` advertises only tested behavior:

| Extension | Version | Behavior |
|---|---:|---|
| `formPost` | 1 | Form POST requests are accepted. |
| `apiKeyAuthentication` | 1 | `apiKey` can replace `u/p` or `u/t/s`; `tokenInfo` resolves it to a username. |
| `transcodeOffset` | 1 | `timeOffset` seeks transcoded playback. |
| `songLyrics` | 1 | Plain and line-synchronized lyrics by song ID. |

Word-level lyrics, translations and other `songLyrics` v2 fields are not
declared. Do not infer support for an extension that is absent from this list.

## Errors

Protocol errors keep the normal Subsonic envelope and include numeric `code`
and `message`. Important codes include:

| Code | Meaning |
|---:|---|
| 0 | Generic error or method not implemented. |
| 10 | Required parameter missing. |
| 40 | Authentication failed. |
| 50 | User lacks the required role. |
| 70 | Requested resource is missing or inaccessible. |

Every protocol answer is HTTP `200`, success and failure alike: the outcome
lives in the envelope `status` and, when it failed, in `error/code`. Do not
branch on the HTTP status — it carries no protocol meaning here. Byte-range
responses on `stream` and `download` are the exception and still answer `206`
and `416`, because those are transport facts rather than protocol outcomes.
Resource lookups are tenant-scoped; code `70` does not reveal whether a foreign
UUID exists. Authentication throttling is reported as code `40`, identical to a
wrong password.

## Browser-hosted Subsonic clients

Set an exact comma-separated origin allow-list, for example:

```dotenv
WAVEFLOW_ALLOWED_ORIGINS=http://127.0.0.1:9180,https://player.example.com
```

Allowed origins may use GET, form POST and OPTIONS and can read the range
headers needed for web audio playback. Wildcard origins are intentionally not
supported with credential-bearing requests.

## Public shares

`createShare` returns an absolute URL when `WAVEFLOW_PUBLIC_URL` is configured,
otherwise a relative `/share/{token}` URL. `getShares` and `updateShare` hand
the owner the same URL on every read, derived again from the instance key;
only the native API's later reads and synchronization snapshots omit it. The
public metadata payload contains token-scoped stream URLs and cannot stream
tracks outside the share.

The URL is meant to be opened in a browser: a request that asks for HTML is
handed the web client, which plays the share, and every other caller keeps the
JSON document. Opening the document counts one visit; streaming counts none.
Each `streamUrl` carries the visit's pass and must be used as given, and offers
the original or, with `format=mp3`, a fixed 192 kbit/s MP3 — nothing else. A
visit cap can be set from the native API and the web client; `createShare` and
`updateShare` have no parameter for one. See
[RFC-020](../rfcs/RFC-020-playlists-and-shares.md).
