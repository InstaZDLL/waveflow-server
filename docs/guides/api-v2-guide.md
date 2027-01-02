# WaveFlow native API v2 integration guide

This guide explains how a native, web or automation client uses WaveFlow's
JSON API. The generated contract remains the source for exact schemas:

- `GET /openapi.json` — OpenAPI document;
- `GET /reference` — interactive Scalar reference;
- [RFC-003](../rfcs/RFC-003-waveflow-sync-v2.md) — durable synchronization
  semantics.

Examples use `https://music.example.com` as the server and placeholders such as
`ACCESS_TOKEN`, `TRACK_UUID` and `DEVICE_UUID`. JSON field names are
case-sensitive. Public identifiers are UUIDs and timestamps are Unix
milliseconds.

## Base URL and probes

Do not append `/api/v2` when saving the server URL. The base URL is the origin:

```text
https://music.example.com
```

Unauthenticated probes:

```bash
curl https://music.example.com/health
curl https://music.example.com/ready
```

`/health` proves that the process responds. `/ready` additionally verifies
SQLite access; scan progress and FFmpeg capability do not affect readiness.

`/health` also names the running version and, as `source`, where its source
is: the repository at the tag of that version (AGPL-3.0 §13). The web client
links to it under the sign-in form and in Settings.

### Correlating a request

Every response carries `x-request-id`, minted by the server, and that value is
what its logs record for the request. Quote it when reporting a problem and an
operator can find the request.

An `x-request-id` you send is ignored — dropped before anything reads it, and
replaced. Correlation across a reverse proxy still works, in the other
direction: record the id the response came back with rather than imposing one,
which is what a proxy in front of a server it does not name for should do
anyway.

From a browser on another origin, do not send it at all. The header is exposed
so that `fetch` can read the id off the response, and deliberately not allowed
on the way in, so a request carrying it fails its preflight rather than being
quietly ignored.

### First-run setup

On a new data directory, `GET /api/v2/setup` returns `{"required":true}`. The
embedded browser UI can then create the first administrator. The setup write
requires an exact same-origin `Origin` header **and the one-time setup token**
([RFC-019](../rfcs/RFC-019-exposure-hardening.md)): the content of `setup-token`
in the data directory, or the value of `WAVEFLOW_SETUP_TOKEN` when the operator
chose one.

```bash
curl -X POST https://music.example.com/api/v2/setup \
  -H "Origin: https://music.example.com" \
  -H "Content-Type: application/json" \
  -d "{\"username\":\"admin\",\"password\":\"replace-with-at-least-12-characters\",\"setup_token\":\"$(cat data/setup-token)\"}"
```

It returns `201` with `{"user_id":"USER_UUID","library":null}`. When the
operator set `WAVEFLOW_MUSIC_DIR`, as the Docker image does, `library` is the
first library setup registered from that folder and the scan it queued,
`{"library_id":"LIBRARY_UUID","scan_id":"SCAN_UUID"}`. Setting the variable
does not guarantee one: `library` stays `null`, with the same `201`, when the
folder is missing or is not a directory, and when it is too slow to answer
within five seconds, in which case the library appears in
`GET /api/v2/libraries` once it is made. Read the list rather than this field
to know what exists. A missing or wrong token is
`403` with the code `setup_token_rejected`, and once an account exists the
request is `409`. Operators may instead use the `account create-admin` CLI command
shown in the main README.

## Authentication choices

### Native username/password session

Use the web password, not the dedicated Subsonic password:

```bash
curl -X POST https://music.example.com/api/v2/auth/login \
  -H "Content-Type: application/json" \
  -d '{
    "username": "listener",
    "password": "correct horse battery staple",
    "device_name": "My integration"
  }'
```

The response has this shape:

```json
{
  "access_token": "wfa_...",
  "refresh_token": "wfr_...",
  "token_type": "Bearer",
  "expires_in": 900,
  "user": {
    "id": "USER_UUID",
    "username": "listener",
    "role": "user"
  },
  "device_id": "DEVICE_UUID"
}
```

Send the access token on protected requests:

```bash
curl https://music.example.com/api/v2/libraries \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

Access tokens are short-lived. Refreshing rotates the refresh token; replace
the stored token pair atomically and never reuse the old refresh token:

```bash
curl -X POST https://music.example.com/api/v2/auth/refresh \
  -H "Content-Type: application/json" \
  -d '{"refresh_token":"REFRESH_TOKEN"}'
```

Revoke the current access session with:

```bash
curl -X POST https://music.example.com/api/v2/auth/logout \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

### Long-lived API token

An operator can create a token for automation:

```powershell
cargo run -- token create --actor admin --username listener --name "Home automation"
```

The command prints the plaintext once. Use it directly as a Bearer token. It
has no refresh flow and must be revoked administratively when no longer needed.

The token is written to standard output on its own, and everything else the
command says goes to standard error — so it can be captured without being read
off a terminal that would then keep it. Create the file closed first: the shell
opens it before the command writes anything, and a redirection into a file that
already exists truncates it without touching its mode, so a `umask` alone would
not rescue one left readable by an earlier run.

```bash
install -m 600 /dev/null token
cargo run -- token create --actor admin --username listener --name "Automation" > token
```

`install` is a POSIX tool and has no PowerShell equivalent, so on Windows create
the file, strip its inherited permissions, and redirect into it — the
redirection truncates that file rather than making a new one, so the access
control list set here survives:

```powershell
Remove-Item -ErrorAction Ignore token
New-Item -ItemType File token | Out-Null
icacls token /inheritance:r /grant:r "${env:USERNAME}:(R,W)" | Out-Null
cargo run -- token create --actor admin --username listener --name "Automation" > token
```

Use PowerShell 7 or later. Windows PowerShell 5.1 writes UTF-16 through `>`,
which is not what anything reading the token back will expect.

### Browser session

Browser clients use `/api/v2/web/auth/login`, `/refresh` and `/logout`. Login
requires an exact `Origin` matching the server origin. The response exposes
only the short-lived access token to JavaScript; the rotating refresh token is
an `HttpOnly`, `SameSite=Strict` cookie.

Refresh and logout require all of the following:

- credentials/cookies enabled on the request;
- the exact accepted `Origin`;
- the readable `waveflow-csrf` cookie copied into the
  `X-WaveFlow-CSRF` request header.

Logout answers `200` with `{ "end_session_url": "…" }` when all three hold:
`WAVEFLOW_OIDC_END_SESSION` is on, the session was opened by the identity
provider, and the provider publishes an `end_session_endpoint` it could be
asked for (RFC-031 decision 13). The browser goes to that address next, so the
provider ends its own session too, and comes back to `/login`. Otherwise —
the setting off, a session signed in with a password, no such endpoint, or a
provider that cannot be reached — logout answers `204`. The session here has
ended either way.

A page says whose session it means to end with `X-WaveFlow-Account`, the id
of the account it shows. The refresh cookie is shared by every tab of the
browser, so the one a request leaves with is not always that account's:
another tab may have signed another account in since, or a renewal may have
rotated the token while the request was on its way. With the header, the
server ends the session only when the cookie is that account's live one.
Otherwise it answers `409` with `session_changed`, ends nothing and leaves
the cookies as they are. A value that is not an account id is `422`. Without the header the
route answers as it always did: the cookie's session is ended whoever it
belongs to, and a cookie that names no session is `204` all the same.

`503` means the session could not be ended. It is still live, and the cookies
are kept, so that the browser can ask again.

What the web client does with a refusal, and what another browser client
should: a refusal the server did answer (`401`, `403`, `409`) is settled by
one `POST /refresh`, which says whom the cookie signs in now. Nobody (`401`):
the session was over already, ended from another tab or on the server, and
that is the sign-out. The same account, renewed since: the sign-out is sent
once more with the new cookies. Another account: nothing is ended, and the
page reads itself again, since it shows the wrong account. Anything else is
a sign-out that was not confirmed. After a `503` the session is still live.
After no answer at all it is not known: the server may have ended it before
the answer was lost. Either way the client keeps what it holds of the
session, the tracks kept offline included, and says where the person asked
that the sign-out could not be confirmed, rather than show a sign-in page
behind which the cookie may still be good. Asked again, a session that was in
fact ended answers as one that is over.

Set `WAVEFLOW_PUBLIC_URL=https://music.example.com` behind a reverse proxy so
origin validation and `Secure` cookies use the public HTTPS origin. Once it is
set, an `Origin` other than that one is `403` with the code `origin_rejected`,
even when it is the address the request actually reached; without it, the
`Origin` must name the request's `Host`. A missing or malformed `Origin` stays
`forbidden`. External
browser clients also need their exact origins in `WAVEFLOW_ALLOWED_ORIGINS`.
Wildcards are rejected.

### Authorization Code + PKCE for desktop

Native interactive clients should use the system browser:

1. Generate a 43–128 character PKCE verifier and keep it private.
2. Compute `challenge = base64url_no_padding(sha256(verifier))`.
3. Generate and retain an unpredictable `state` value.
4. Open the embedded UI route below in the system browser:

```text
https://music.example.com/authorize?client_id=my.desktop&redirect_uri=http%3A%2F%2F127.0.0.1%3A49152%2Fcallback&code_challenge=CHALLENGE&code_challenge_method=S256&state=STATE&device_name=WaveFlow%20Desktop
```

5. After login and consent, validate `state` and the issuer `iss` on the
   redirect, as described below, and exchange the returned `code`:

```bash
curl -X POST https://music.example.com/api/v2/oauth/token \
  -H "Content-Type: application/json" \
  -d '{
    "code": "AUTHORIZATION_CODE",
    "code_verifier": "ORIGINAL_VERIFIER",
    "client_id": "my.desktop",
    "redirect_uri": "http://127.0.0.1:49152/callback"
  }'
```

Only S256 is accepted. Supported redirect shapes are loopback HTTP
(`127.0.0.1`, `[::1]` or `localhost`), HTTPS, and reverse-domain private-use
schemes such as `com.example.player://auth`. There is intentionally no client
registry or client secret. An authorization code expires after ten minutes and
is consumed by its first token request, including a failed request; restart the
authorization flow instead of retrying a spent code.

A `redirect_uri` may carry a query of its own, but not one that names a
parameter of the response: `code`, `state`, `error`, `error_description` or
`iss`. The page refuses to show the consent for one that does, and
`POST /api/v2/oauth/authorize` answers `422`.

#### The issuer of the response

The response names the server that issued it in `iss`
([RFC 9207](https://www.rfc-editor.org/rfc/rfc9207)), whether the person
approved or refused:

```text
http://127.0.0.1:49152/callback?code=CODE&state=STATE&iss=https%3A%2F%2Fmusic.example.com
http://127.0.0.1:49152/callback?error=access_denied&state=STATE&iss=https%3A%2F%2Fmusic.example.com
```

Its value is the origin the browser is on: `scheme://host`, then `:port` when
it is not the scheme's default one, with no path and no trailing slash.

| The page is open on | `iss` |
|---|---|
| a server with `WAVEFLOW_PUBLIC_URL` set | that URL |
| a server without one | the address in the browser's address bar, such as `http://192.168.1.10:4533` or `http://[fd00::10]:4533` |
| Home Assistant's ingress, public URL set or not | Home Assistant's origin, without the ingress path |

`GET /api/v2/web/auth/methods` announces it with
`"authorization_response_iss_parameter_supported": true`. A server that
predates `iss` does not answer the field; read a missing field as `false`.

The same answer carries `public_url` when the server has
`WAVEFLOW_PUBLIC_URL` set: the one origin the browser sign-in is accepted at,
written as `iss` is. Read it before opening the browser. A client that reached
the server at another address, such as `http://192.168.1.10:4533`, would open
an `/authorize` page on which nobody can sign in, the refusal staying on the
page while the client waits; with the field it can tell its user which address
to enter instead. The key is absent when no public URL is set, where the page
works at whatever address reaches it, and under Home Assistant's ingress. The
route takes no credential, so the address is readable by anyone who reaches
the server.

What a client does with it, before it reads `code` or `error` and before it
sends anything to a token endpoint:

1. **A repeated `iss` is refused**, always, even when the values are equal.
2. **An `iss` that is present must name the origin the client opened**, whatever
   the server announced. Parse both and compare scheme, host and port, the
   default port filled in; do not compare the strings, and leave out a path
   the client's address may carry. A value that does not parse is refused.
3. **An absent `iss` is refused when the server announced it**, and accepted
   otherwise, since the server is then an older one.

Read the announcement from the address about to be opened, before opening it.
A refused response ends the attempt: discard the `code` and the verifier, and
start again only when the person asks to.

The origin compared is the one of the URL handed to the browser, and a redirect
on the way changes the browser's. A client given `http://music.example.com` by
someone whose proxy sends everybody to `https` would therefore refuse the
response. Settle the address first: when a request to the server is redirected
to another origin, take that origin as the server's address, for the browser
and for every later request, the token exchange included. Never adopt an origin
from the authorization response itself.

Two limits are worth knowing:

- RFC 9207 asks for an `https` issuer. A server on a local network over plain
  `http` departs from it and names its `http` origin. The comparison is the
  same, but nothing on such a network proves which machine answered.
- An origin does not tell apart two servers published under two paths of one
  host.

A program that calls `POST /api/v2/oauth/authorize` itself, with an API token
and no browser, is answered as before. On a server with no public URL, its
`redirect_to` carries `iss` only when the request has an `Origin` that matches
its `Host`: the server names no address it has not checked. That is the one
response without `iss`; the consent page always sends one.

## Catalogue

All catalogue queries are filtered by the authenticated account's library
memberships. An inaccessible or foreign UUID normally returns `404`, not a
distinguishing permission error.

A track whose file is gone, and an album whose files all went, are treated the
same way: `GET /api/v2/tracks/{track_id}` or `GET /api/v2/albums/{album_id}`
answers `404`, and they leave every catalogue listing and search until the files
come back. The account's own data about them is not a catalogue listing:
`GET /api/v2/favorites` and `GET /api/v2/ratings` keep their ids, so a client
should not drop a local favourite or rating because the item went missing.

**One row per track, when a library holds a track twice.** Two files of one
library are **versions** of each other when their tags name the same track of
the same album and their durations are within three seconds
([RFC-036](../rfcs/RFC-036-received-files-filing-and-duplicates.md) decisions
4 to 6): the FLAC an operator filed and the MP3 of it a client sent, say. One
of them stands for the group, chosen by the server: one a manager pinned
(see below), then lossless before lossy, a
lossless file measured as carrying a lossy signal counting as lossy, then the
higher sample rate and bit depth or the higher bitrate, then a file the
operator filed before one a client sent, then the older one. Every track
carries two fields:

| Field | Meaning |
|---|---|
| `version_of` | `null` on the track that stands for its group, and on a track with no other version; on the others, the id of the track that stands for them |
| `version_count` | How many versions the group holds, the track included; `1` for a track alone |

What is **browsed** names only the track that stands for its group: an
album's tracks with its `song_count` and `duration_ms`, an artist's top
songs, a genre's songs and its `song_count`, `GET /api/v2/songs` in its
alphabetical, newest, random, by-year and by-genre orders, search, similar
songs, the mixes, a filed folder and **To sort** with their counts.

A group is found by what any of its files says, and answered once. Two files
of one recording can carry two titles: a search on either finds the track
that stands for the group. An artist's songs are read from the credits of
the file that stands for it. A **smart playlist** reads its rules over
every version and names each group once, by the version that stands for it
when that one passes the rules and otherwise by one that does: a rule on what
the account did (a star, a rating, a play) is kept by the file it was done
on, so a list of starred tracks does not lose one because a better file of it
arrived.

What is **not** narrowed:

- anything addressed by id: `GET /api/v2/tracks/{track_id}`, a stream, the
  queue. A version answers like any track, with its own `version_of`;
- a list a person made: a playlist's entries, a share's tracks (an album
  shared holds every file the album had when the link was made),
  `GET /api/v2/favorites`,
  ratings, the play history, and the `highest`, `frequent`, `recent` and
  `starred` orders of `GET /api/v2/songs`. A favourite set on a version is in
  the favourites whichever version stands for the group today, and it does
  not show on the album's row when another one does;
- `GET /api/v2/libraries/{library_id}/tracks`, the listing a client that
  keeps a mirror rebuilds from, with or without `q`: every track, each with
  the two fields. Draw one row from `version_of`; a client that does not read
  it shows what it showed before;
- the disk listing, `GET /api/v2/libraries/{library_id}/tree`, which is of
  files, and the maintenance pages.

`GET /api/v2/tracks/{track_id}/versions` lists the group of any of its
tracks, the one that stands for it first: each entry is the track, its
`relative_path`, its measured `quality` as `GET
/api/v2/tracks/{track_id}/quality` gives it without the spectrum, and
`received`, true for a file a client sent or a worker delivered, and
`pinned`. A track alone answers itself.

**The duplicates of a library, and the pin.** For a library's owners and
managers; anyone else is answered `404`, as for a library or a track they
cannot see.

| Call | Use |
|---|---|
| `GET /api/v2/libraries/{library_id}/duplicates` | Every track that has another version, a page of groups at a time (`offset`, `limit`): `total`, and `groups`, each with its `versions` as above and `exact`, true when two of them are the same bytes at two paths |
| `PUT /api/v2/tracks/{track_id}/preferred` | Pin this version: it stands for its group before every other rule |
| `DELETE /api/v2/tracks/{track_id}/preferred` | Take the pin off; the rules choose again |
| `GET /api/v2/tracks/{track_id}/file/removal` | What deleting this received file would take, over every account and naming none (`favorites`, `ratings`, `playlist_entries`), and what stands in the way now: `last_version`, `upload_sessions`, `expired_upload_sessions`, `publishing`. Writes nothing |
| `DELETE /api/v2/tracks/{track_id}/file` | Delete a file the server received, and its track: the three counts it removed, `file_removed` and `removal_pending` |

**Deleting a received file.** Only a version whose `received` is true, and
only while its track has another available version: the last one is `409`,
as is a library being scanned, an upload or a worker's publication on the
same bytes, and a file another library holds a track on, which a library
rooted inside this one's folder does. `503` is a disk that did not say what is under the name,
away or slow: nothing was deleted, and the request can be sent again. Read
the removal first and show its counts before asking for
the deletion: favourites, ratings and playlist entries set on that version
go with it and are not carried to the version that stays. An
`expired_upload_sessions` above zero does not forbid asking: the deletion
sweeps those sessions before it decides. The deletion is not undone, and the
same bytes sent again are a new track with a new id. `file_removed` is false
when the file is still on the disk; the track is deleted all the same. With
`removal_pending` true the disk did not let go of it and the server tries
again on its own. With both false the server will not: the file is no longer
one it may remove, having become a link or other bytes, or its library
having moved meanwhile, and it stays where it is for the next scan to read;
or, on a disk slow to answer, it was removed and the disk had not said so
when the request answered.

Both writes answer the track's group as the change made it, read before the
write is let go of. Pinning a version that is already pinned changes
nothing: a request sent again is not a new decision, and does not pass over
a pin somebody else made in between. To put a pinned version ahead of a
later pin, take its pin off and set it again. A pin is
for the library, not for the account that set it, and it is on a track: it
holds for whatever group that track is in when the groups are drawn again. Of
two pinned versions that end in one group, the one pinned last stands. A
pinned track that goes missing pins nothing until it is back, and cannot be
pinned while it is away (`404`). A track with no other version can be pinned
all the same: the pin speaks the day it has one. A file moved or renamed on
disk keeps its track, and so its pin.

The groups are the server's to draw, and they move: a file that arrives, goes
missing or is measured can change which version stands for a group, and what
the groups of its album are. Each track whose two fields changed gets an
`upsert` in its library's events (see *Learning that a catalogue changed*), so
a mirror reads it again; it is never asked to work the groups out.

```bash
# Visible libraries
curl https://music.example.com/api/v2/libraries \
  -H "Authorization: Bearer ACCESS_TOKEN"

# Tracks in one library; offset defaults to 0 and limit to 100
curl "https://music.example.com/api/v2/libraries/LIBRARY_UUID/tracks?q=bjork&offset=0&limit=100" \
  -H "Authorization: Bearer ACCESS_TOKEN"

# Search, across every library the account sees or narrowed to one
curl "https://music.example.com/api/v2/search?q=bjork&offset=0&limit=100" \
  -H "Authorization: Bearer ACCESS_TOKEN"
curl "https://music.example.com/api/v2/search?q=bjork&library_id=LIBRARY_UUID" \
  -H "Authorization: Bearer ACCESS_TOKEN"

# Details
curl https://music.example.com/api/v2/tracks/TRACK_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN"
curl https://music.example.com/api/v2/albums/ALBUM_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN"
curl https://music.example.com/api/v2/artists/ARTIST_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN"

# An artist's most played tracks, for this account; limit defaults to 10
curl "https://music.example.com/api/v2/artists/ARTIST_UUID/top-songs?limit=10" \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

`POST /api/v2/catalog/lookup` reads tracks, albums and artists by id in one
request, for a client that holds ids — the sync journal names favourites,
ratings and history by id alone — and needs what to show for them. The body is
`{"tracks": [...], "albums": [...], "artists": [...]}`, every list optional and
at most 500 ids long (`422` past that). The answer has the same three keys, in
the shapes of `/songs`, `/albums` and `/artists`: each list in the order its
ids were asked, each id once. An id the account cannot see, an entity deleted
or a track whose file has gone is left out; it fails nothing else in the batch.

```bash
curl -X POST https://music.example.com/api/v2/catalog/lookup \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"tracks":["TRACK_UUID"],"albums":["ALBUM_UUID"],"artists":["ARTIST_UUID"]}'
```

`GET /api/v2/songs/by-genre` takes a required `genre` and pages through it; `GET
/api/v2/songs/random` draws a selection in SQL, with optional `genre`,
`from_year` and `to_year`. Both match the genre on its canonical name like
every other genre filter, and both are the native form of a Subsonic method
(`getSongsByGenre`, `getRandomSongs`) resolving through the same service.

`GET /api/v2/artists/{artist_id}` carries an `enrichment` object: what metadata
providers said about the artist, when an operator switched enrichment on
([RFC-011](../rfcs/RFC-011-metadata-enrichment.md)). It is always present, and its
`state` says which of four situations holds, because absence could not:

| `state` | meaning |
| --- | --- |
| `disabled` | no provider is configured; nothing has been asked and nothing will be |
| `pending` | a provider has not answered yet; ask again shortly |
| `ready` | there is something to show |
| `none` | every provider answered, and none has anything this account can be shown |

`bio` (`summary`, `full`) and `similar` (`artists`, each an artist summary) are
`null` when there is nothing, and each carries its own `source` — `provider`
and `fetched_at` — because the fields are merged across providers and may come
from different ones. `similar` lists only artists in libraries this account
belongs to. The page never waits on a provider: the first request schedules
the lookup and answers `pending`.

`GET /api/v2/artists/{artist_id}/songs` answers that artist's tracks, record by
record: by year, the undated last, then disc and track. They are the tracks
credited to the artist and those of the records credited to them as album
artist, one row per recording. Paged by `offset` and `limit`, 500 at most.

`GET /api/v2/artists/{artist_id}/top-songs` answers that artist's most played
tracks **for the calling account**, ordered by `play_count` and then by title.
It is the native form of `getTopSongs`, through the same service.

It is computed from local listening history alone — `play_event` — and not from
any remote notion of popularity. Metadata enrichment, when an operator switches
it on, asks providers about artists, never about plays.
Three consequences worth knowing before building on it:

- **a track the account has never played is absent**, not last, so a fresh
  account gets `[]` rather than a discography in an arbitrary order;
- **the count is per account**, like `play_count` everywhere else, so two
  members of one library get two different answers;
- **a track counts for an artist two ways**: it credits the artist in its own
  `artist` role, or its album is credited to the artist as album artist. The
  second is what keeps a record whose files credit performers per track from
  having a page full of albums and an empty most-played list.

`limit` defaults to 10 and is bounded like every other listing
(`1 <= limit <= 500`). An artist the account cannot reach answers `404`,
indistinguishably from one that does not exist.

`GET /api/v2/search` applies `offset` to all three kinds, and accepts
`artist_offset`, `album_offset` and `song_offset` to page one of them on its
own — which is what a client that has exhausted the artists but not the songs
needs, and what `search3` has always allowed.

It also accepts `library_id`, since 2026-09-14, and narrows all three kinds
with it. Absent means every library the account can see, so this parameter
narrows without becoming mandatory. The index itself is server-wide: what the
parameter restricts is the rows a match resolves to, which is where tenancy
already lived.

This brings the native surface level with the façade rather than ahead of it.
`search2`/`search3` have honoured `musicFolderId` all along, through
`catalog_search` — a separate path with its own three queries, sharing the
index and the projections but not the method. The frozen contract is therefore
untouched by this change.

Browse and search pages accept `offset >= 0` and `1 <= limit <= 500`.
`GET /api/v2/albums` and `/artists` additionally accept an optional
`library_id`. A `SongItem` contains stable `id`, optional `album_id` and
`artist_id`, metadata, `artwork_hash`, and the full-file BLAKE3 `full_hash`. It
also carries what the file is — `codec`, `suffix`, `size`, `bitrate`,
`duration_ms` — and the decoded audio properties `sample_rate`, `channels` and
`bit_depth`, the per-account `play_count` and `last_played_at`, and the
structured `artists` (every credit in tag order, each `{id, name}`) and `genres`
lists, plus the tag fields `musicbrainz_id` (the MusicBrainz recording
identifier), `bpm`, `sort_name`, `comment`, the `isrc` list and the four
`replay_gain_*` measurements, the `moods` list and `explicit_status`.
`artist`/`artist_id` stay the display string and the primary credit, so a client
that only wants one name needs no change.

Each tag field is filled by the first scan that runs after the release adding it,
and reads empty before that — the album and artist `musicbrainz_id` are the
most recent, so a library scanned for the earlier tag fields still needs one more
pass to carry them.

An `AlbumItem` carries `song_count` and `duration_ms` for the whole album, so a
listing never has to load the tracks to size it, plus `is_compilation`,
`play_count`, `last_played_at` and `musicbrainz_id`. An `ArtistItem` carries
`musicbrainz_id` too. An `AlbumItem` also carries `artists` and `genres`, derived
from its available tracks.

It carries `release_types` as the files spelled them, and since
[RFC-022](../rfcs/RFC-022-playback-and-web-client.md) a `release_group` derived
from them: one of `album`, `ep`, `single`, `live` or `compilation`. Group a
discography by that field rather than by the raw types, whose vocabulary and
separators vary by tagger. The rule, applied in order: a compilation flag or
type, then a `live` type, then `ep`, then `single`; anything else, or no type
at all, is an `album`.

`GET /api/v2/artists/{artist_id}` also carries `appears_on`: the albums of which
at least one available track credits the artist in its `artist` role, and on
which the artist is not an album artist — a guest appearance, a split single.
Credits in other roles (composer, producer, performer) do not count. It is
present on that route only; `GET /api/v2/artists/{artist_id}/albums` stays the
album-artist list.

Those two are release and artist identifiers, not the recording identifier a
`SongItem` carries under the same name, and neither is read from a single file.
Tracks of one album routinely disagree — a library assembled over years holds
files tagged against different releases of the same record — so an album takes
the identifier most of its available tracks agree on, recomputed at the end of
every scan, with ties falling to the earliest disc and track so two scans of
unchanged files answer the same thing. An artist takes it from the tracks it is
the first credit of, because the tag is one value on a file that may credit
several artists.

## Album discovery

`GET /api/v2/albums` orders and filters in SQL. `sort` takes the same ten values
as the Subsonic `type` parameter — both surfaces resolve to the same query — so
a home screen is one request rather than a full catalogue page-through:

| `sort` | Result |
|---|---|
| `alphabeticalByName` (default) | By title, case-insensitive |
| `alphabeticalByArtist` | By album artist, then title |
| `newest` | Most recently added first |
| `highest` | Rated albums only, best first |
| `frequent` | Played albums only, most played first |
| `recent` | Played albums only, most recently played first |
| `starred` | Favorited albums only, most recently starred first |
| `random` | Shuffled |
| `byYear` | Within `from_year`/`to_year`, ascending |
| `byGenre` | Albums holding at least one track of `genre` |

`byGenre` requires `genre` and answers `422` without it, rather than silently
returning an unfiltered catalogue. Genre matching is on the canonical form, so
`hip hop`, `Hip-Hop` and `HIP HOP` are one genre. For `byYear`, supplying the
bounds reversed (`from_year=2020&to_year=2000`) returns the range in descending
order, matching Subsonic. An unknown `sort` is a `422`.

```bash
# Recently added, first page
curl "https://music.example.com/api/v2/albums?sort=newest&limit=20" \
  -H "Authorization: Bearer ACCESS_TOKEN"

# One decade, oldest first
curl "https://music.example.com/api/v2/albums?sort=byYear&from_year=1990&to_year=1999" \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

`GET /api/v2/genres` lists the genres the account can see with their song and
album counts, optionally narrowed by `library_id`. Counting groups by canonical
name, so one genre spelled differently across libraries is a single row:

```bash
curl https://music.example.com/api/v2/genres \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

```json
[{ "name": "Ambient", "song_count": 128, "album_count": 11 }]
```


Artwork accepts either an `artwork_hash` or an authorized track, album or
artist ID:

```bash
curl https://music.example.com/api/v2/artwork/ARTWORK_HASH \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  --output cover.jpg
```

**The two forms cache differently, because they are not the same resource.**

Addressed by an `artwork_hash`, the hash *is* the content: the URL can never
answer differently, and it carries
`Cache-Control: private, max-age=31536000, immutable` so a client stops asking
altogether.

Addressed by a track, album or artist ID, the lookup resolves whichever cover
that entity carries **now** — a rescan finding new embedded art moves it. Those
carry `Cache-Control: private, no-cache` and stay revalidatable. Both forms send
an `ETag` of the artwork hash and honour `If-None-Match`, so revalidating an
alias costs a `304` rather than a second transfer of the same bytes. A client
that wants the cheap form should read `artwork_hash` off the song and address
the canonical URL.

Neither form is `public`, and neither will become so: the route is authenticated
and tenant-checked, and two accounts whose libraries hold the same cover share
its hash — a shared cache keyed on the URL would hand one tenant's artwork to
another with no credential presented. A private cache is the client's own and
loses nothing by the restriction.

Lyrics return embedded or `.lrc`/`.txt` sidecar content. A sidecar need not be
UTF-8: a byte-order mark names its encoding, and otherwise one such as GB18030,
Big5, Shift_JIS or a Windows code page is recognised from the bytes. Synchronized
line starts are milliseconds; plain lines omit `start`:

```bash
curl https://music.example.com/api/v2/tracks/TRACK_UUID/lyrics \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

Once an operator sets `WAVEFLOW_LYRICS_PROVIDERS=lrclib`, a track with no
lyrics of its own — none embedded, no sidecar, no upload — is looked up on
LRCLIB the first time it is asked for, and its sheet carries
`"source": "lrclib"`, synced when LRCLIB has timings, in language `xxx`
([RFC-024](../rfcs/RFC-024-lyrics-stats-and-mixes.md)). The request waits at most
four seconds for LRCLIB; a slower answer is in the next one. A track with
lyrics of its own is never looked up.

## Statistics, mixes and similar songs

What an account's own listening and the catalogue suggest
([RFC-024](../rfcs/RFC-024-lyrics-stats-and-mixes.md)). Nothing here leaves the
server.

```bash
# This account's listening over the last 7 days, in the listener's days
curl "https://music.example.com/api/v2/stats?period=7d&utc_offset_minutes=120" \
  -H "Authorization: Bearer ACCESS_TOKEN"

# Today's mixes in one library, and one of them
curl "https://music.example.com/api/v2/mixes?library_id=LIBRARY_UUID" \
  -H "Authorization: Bearer ACCESS_TOKEN"
curl "https://music.example.com/api/v2/mixes/genre%3Ajazz?limit=30" \
  -H "Authorization: Bearer ACCESS_TOKEN"

# Songs like an artist, an album or a track
curl "https://music.example.com/api/v2/similar-songs/ARTIST_UUID?limit=20" \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

`GET /api/v2/stats` takes `period` (`7d`, `30d` — the default —, `365d` or
`all`), `utc_offset_minutes` (−840 to 840) and `limit` (each top list, 1 to
50, default 10). It answers `totals` (listens, an estimated `listening_ms` —
the listened tracks' durations summed —, distinct tracks, albums and artists),
`top_tracks`, `top_albums`, `top_artists` and `top_genres` with their listen
counts, a `timeline` of `{label, plays, listening_ms}` per day (`7d`, `30d`) or
per month (`365d`, `all`) — every bucket of a bounded period present, empty ones
included —, and the period's `first_play` and `last_play`. A listen is a
scrobble with `submission=true`; only this account's, on tracks it can still
reach, are counted.

`GET /api/v2/mixes` lists today's mixes, each `{id, kind, genre, decade,
track_count, artwork_hashes}`; `GET /api/v2/mixes/{mix_id}` answers one with its
`songs`. The ids are `most-played`, `never-played`, `forgotten-favourites`,
`recently-added`, `genre:<name>` and `decade:<first year>`; a client names a mix
from its `kind` and parameter, since the server sends no display text. A mix is
the same all day — it is seeded with the account, the mix and the day in
`utc_offset_minutes` — holds at most `limit` tracks (1 to 100, default 50), and
no artist fills more than a tenth of it. A mix with no track is not listed and
answers `404`, like an unknown id. Mixes are not exposed on Subsonic.

`GET /api/v2/similar-songs/{id}` is the native `getSimilarSongs`: a draw,
balanced across artists, from the artist behind the id and its neighbours — a
configured metadata provider's when it names any the account can see, the
catalogue's own otherwise (co-credits, shared genres, a close era, this
account's listening). `limit` is 0 to 500, default 50.

## Playback

Clients able to send headers can stream directly:

```bash
# Original bytes, including HTTP Range support
curl "https://music.example.com/api/v2/tracks/TRACK_UUID/stream?format=raw" \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Range: bytes=0-1048575" \
  --output part.bin

# Opus transcode at 96 kbit/s, seeking 30 seconds into the source
curl "https://music.example.com/api/v2/tracks/TRACK_UUID/stream?format=opus&bitrate=96&offset_ms=30000" \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  --output track.ogg
```

Valid formats are `raw`, `mp3`, `opus` and `aac`. `aac` is AAC-LC in an ADTS
stream (`audio/aac`), added by
[RFC-022](../rfcs/RFC-022-playback-and-web-client.md); a client that must work
against an older server reads `formats` from `GET /api/v2/transcode/status`
before offering it. Any other value is refused with `400`: unlike the Subsonic
façade, this API does not fall back to a format nobody asked for. Byte ranges
apply to originals and completed cached transcodes. A live transcode uses temporal `offset_ms` and a
chunked response; it does not implement arbitrary output-byte ranges.

Seeking a live transcode through `offset_ms` abandons the stream that was
filling the cache, and the stream that replaces it is not the whole track. The
seek therefore also has the server transcode the whole track into its cache
behind it, at the lowest priority there is: only when a transcode slot is free
beyond the one it takes, and never against the account's own limit. The next
play of the track is then a cached file with byte ranges. A server too busy to
spare the slot skips it and a later seek asks again; a server configured with a
single transcode slot never has one to spare.

What that costs was measured on 2026-09-12 against a real library, rather than
assumed: a track of six minutes forty at 96 kbit/s was encoded whole and
committed about a second after the seek's own stream had finished. The extra
slot is held for seconds, not for the length of the track.

### Correcting a track's tags

`PATCH /api/v2/tracks/{track_id}` writes corrections that survive a rescan
**without touching the file**. `full_hash` therefore never moves, so a client
holding a content-based link to the track still holds it afterwards.

```bash
curl -X PATCH https://music.example.com/api/v2/tracks/TRACK_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"title":"Misspelled Title","year":1998}'
```

**The body is a partial patch, and every field has three states:**

| In the body | Effect on that field's correction |
| --- | --- |
| absent | left exactly as it is |
| `null` | removed — the field shows what the file says again |
| a value | set |

So `{}` changes nothing, and correcting the title never touches a comment that
another client corrected. A blank string reads as `null`: a track with no title
is not a correction worth storing.

```bash
# Remove the year correction, keep every other one.
curl -X PATCH https://music.example.com/api/v2/tracks/TRACK_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"year":null}'
```

Until #177 this route was wholesale: the body was the complete set, and a field
left out was *erased*. That dropped whatever a client did not mention, including
corrections made by somebody else. A client that always sends every field it
edits, `null` included, behaves identically under both; one that relied on
omission to clear a correction must now send `null`.

`GET /api/v2/tracks/{track_id}/overrides` answers the corrections on their own,
beside what the file says, for an editor that has to show which is which.

Correctable: `title`, `sort_title`, `year`, `track_number`, `disc_number`,
`musicbrainz_recording_id`, `comment`, and the two lists `artists` and `genres`.

```json
{ "artists": ["Corrected Performer"], "genres": ["Ambient"] }
```

The lists are **lists**, not the `;`-joined string a file carries. That form
exists because a tagger writes names however it likes and the mapper has to guess
where one ends; a correction arrives already separated, so re-parsing it would
give back the ambiguity it was made to settle — and would lose any name holding
the separator. An empty list is a correction meaning the track credits nobody.

**Sending `null` for a list removes the correction and restores what the file's
tags say** — which the server can only do by re-reading the file, since the
correction replaced those rows in the catalogue. A track whose file cannot be
read at that moment refuses the whole request rather than half-clearing it.
Leaving the list out keeps the correction and reads nothing.

Correcting `artists` displaces only the track's own `artist` credits. A composer
or a conductor comes from the file and is untouched, which is why a correction
does not flatten the other twelve roles.

**Album and album artist are not correctable**, and not by oversight: `album_id`
is *derived* from them, so changing one moves the track to a different album —
minting one if it does not exist and orphaning the old — rather than relabelling
it. That is re-identification, and it needs its own decision.

A correction belongs to the library, not to the account that made it: every
member sees it, and only a member who may already spend the owner's disk on a
rescan may write one. A listener gets `404`, like every refusal that would
otherwise confirm what a caller cannot reach. Corrections are announced on the
library feed above, not in the user journal.

### Learning that a catalogue changed

`/api/v2/sync/changes` converges **user** state — favourites, ratings, play
history, playlists, shares, bookmarks, the queue. It says nothing about the
catalogue, and never has.

`GET /api/v2/libraries/{library_id}/events?after=&limit=` is the counterpart for
**library** state. Its cursor is a different sequence and advances for different
reasons, so it is a separate route with a separate cursor: a rescan must not move
a client's position in its own user journal.

```json
{
  "events": [
    {
      "cursor": 41,
      "entity_type": "track",
      "entity_id": "…",
      "action": "upsert",
      "payload": { "full_hash": "…" },
      "changed_at": 1756142400000
    }
  ],
  "next_cursor": 41,
  "has_more": false,
  "purged_through": 0
}
```

`purged_through` is the highest cursor retention has already cut away. A cursor
strictly below it is refused with **409**, and the only way back from there is
the snapshot — so subtract it from the cursor you hold to know how much slack
you have, and spend that slack deliberately. Resyncing on a network you like,
while the application is idle, is a different experience from resyncing at the
moment the server refuses you.

It is what was *purged*, not what survives: a feed whose oldest surviving row
sits at a high cursor has lost nothing, it merely started late. Measure against
the cursor **you** hold, not against `next_cursor` — that one is the end of the
page just served, so it tells you the margin you will have after applying it.

A track `upsert` carries the file's `full_hash`, and it is the only place on the
wire that does. **A file retagged outside the API keeps its track id while its
bytes move** — the scan's skip test compares hashes, so different bytes make it
apply the track again. A client holding a content-based link has no other way to
learn its link went stale.

Membership is enforced in the query itself, not by a check the query then trusts.
A caller who is not a member of the library gets `404`, not `403`, and a member
who loses access stops receiving on the next request — there is no subscriber
list to fall out of step.

A cursor below what has been purged answers `409`: the feed refuses to hand back
a surviving tail that would look like a successful catch-up, and the client
re-reads the catalogue instead, then follows from the `events_cursor` that
`GET /api/v2/libraries` now answers for the library. The line it compares against is a recorded
watermark of what was removed, not the oldest row that survives — a feed whose
first event sits at a high cursor has not lost anything, it started late, and the
two are indistinguishable from the rows alone.

See [RFC-007](../rfcs/RFC-007-library-event-stream.md) for the reasoning.

### Transcoding profiles

An account can say once what a client that does not ask should get
([RFC-027](../rfcs/RFC-027-transcoding-profiles.md)).
**A profile applies to `GET /api/v2/tracks/{id}/stream` and to Subsonic
`stream`, when the request names neither a format nor a bit rate**, and to nothing
else. Stream tickets, downloads and public shares keep the original, and a request
that names something gets what it named.

```bash
# The account's default
curl -X PUT "https://music.example.com/api/v2/transcoding-profiles" \
  -H "Authorization: Bearer ACCESS_TOKEN" -H "Content-Type: application/json" \
  -d '{"format": "opus", "bitrate": 128}'

# One Subsonic client on the original, under the name it sends as `c`
curl -X PUT "https://music.example.com/api/v2/transcoding-profiles" \
  -H "Authorization: Bearer ACCESS_TOKEN" -H "Content-Type: application/json" \
  -d '{"client": "Feishin", "format": "raw"}'
```

`PUT` replaces a whole row. `bitrate`, from 32 to 512, is a ceiling: a source at or
under it stays the original, and one of unknown bit rate is encoded. Left out, it
takes the format's default. `raw` is for a client's row only and takes no bit rate.
An account holds at most 32 rows, and a 33rd answers `409`. `GET` answers the
`profiles` and the `seen_clients`, the names this account's Subsonic clients have
streamed with without asking since the server started.
`DELETE /api/v2/transcoding-profiles?client=Feishin` removes a row, and without
`client` the default; it answers `204` whether or not the row was there.

A native client that names nothing and seeks by byte range will meet the `416` a
live transcode gives past the first byte, under an account with a default. Name a
format, `raw` included, if that is not what you want.

### When a transcode is refused

Transcoding is bounded twice: once for the whole server and once per account.
`GET /api/v2/transcode/status` reports both ceilings alongside `active`, so a
client can size its own concurrency before asking rather than discovering the
limit by being refused. It also lists the `formats` a transcode can produce:

```json
{
  "available": true,
  "active": 1,
  "global_limit": 4,
  "per_user_limit": 2,
  "formats": ["mp3", "opus", "aac"]
}
```

Over either ceiling the stream route answers `429` with `Retry-After`.
**Honour it — do not fall back to `format=raw`.** A `429` means transcoding
capacity is saturated, and the original is several times the bytes of the
transcode that was refused: falling back replaces a bounded CPU cost with an
unbounded one on the network, over the very link that made transcoding
desirable, at the moment every other client is doing the same. Retry with
jitter and a bounded number of attempts; drop to `raw` only after those are
spent, only where the link can carry it, and say so in the interface.

Browser media elements cannot attach a Bearer header. Mint a sealed ticket,
then resolve the returned relative URL against the same server origin:

```bash
curl -X POST https://music.example.com/api/v2/tracks/TRACK_UUID/stream-ticket \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

```json
{
  "url": "/api/v2/stream/SEALED_TICKET",
  "expires_at": 1787000000000
}
```

The default ticket lifetime is one hour and is configurable with
`WAVEFLOW_STREAM_TICKET_TTL_SECS`. Cache the URL only until `expires_at`.
Redeeming a ticket rechecks current library access. An invalid, expired or
revoked-access ticket returns `404`.

### A track's canvas

A canvas is a short video loop attached to a track and played without sound
over it ([RFC-009](../rfcs/RFC-009-track-canvas.md)). A person gives it, so no
scan finds one, and it lives in a store of the server's rather than in the
library's folder.

| Route | Purpose |
|---|---|
| `PUT /api/v2/tracks/{track_id}/canvas` | Place a loop, replacing the one the track carried |
| `DELETE /api/v2/tracks/{track_id}/canvas` | Take it away |
| `GET /api/v2/tracks/{track_id}/canvas` | The loop the track carries now; revalidate it |
| `GET /api/v2/canvas/{canvas_hash}` | A loop by its content, immutable under that URL |
| `POST /api/v2/tracks/{track_id}/canvas-ticket` | A URL a `<video>` element can play |
| `GET /api/v2/canvas-stream/{ticket}` | What that URL serves |

Placing one takes an `owner` or `manager` of a library whose operator has set
`accepts_canvas`. The body is the file itself, whole, under the route's own
ceiling (`WAVEFLOW_CANVAS_MAX_BYTES`, 4 MiB by default). The server reads the
bytes rather than the name: it keeps an mp4 or a webm carrying a video stream
that runs no longer than `WAVEFLOW_CANVAS_MAX_DURATION_SECS`, and takes any
soundtrack out before storing it. The answer names what was stored:

```json
{
  "url": "/api/v2/canvas/BLAKE3_HEX",
  "hash": "BLAKE3_HEX",
  "format": "webm",
  "byte_size": 312004
}
```

Placing and removing are writes: a credential limited to reading, such as an
API token whose scopes name `read` alone, is answered `403` on both, whatever
its account may do. That `403` carries no body, as no refusal of these routes
does: there is no `code` to read. Past that, a refusal is `404` when the track is missing,
the account may not place a
canvas or the library takes none — the three are not told apart — `409` when
the library's canvas quota is full, `413` over the size ceiling and `422` for a
file that is not a short loop. Removal is not gated on `accepts_canvas`, so
closing a library to loops never strands the ones it holds; removing from a
track that carries none answers `404`.

The ticket works like the audio one, and neither opens the other. Minting it
checks the link, so it is also how a client asks whether a track has a canvas:
a track without one answers `404`.

### A track's music video

A music video is a video file the operator put in the library beside a track,
named like it ([RFC-029](../rfcs/RFC-029-track-music-video.md)). The scan finds
it, as the desktop app does for a local track, and records the link. There is no
route that places or removes one: the disk is the authority, and the operations
guide says where the files go.

Every track says whether it has one, in its `clip` field: the container and
the size, or `null`. Nothing names the file. A link that appears, changes or
goes reaches the change feed as the track's `upsert`, so a client re-reads the
track.

```json
"clip": { "format": "mp4", "byte_size": 182734112 }
```

| Route | Purpose |
|---|---|
| `GET /api/v2/tracks/{track_id}/clip` | The clip the track has now, whole or by range |
| `POST /api/v2/tracks/{track_id}/clip-ticket` | A URL a `<video>` element can play |
| `GET /api/v2/clip-stream/{ticket}` | What that URL serves |

The file is served as it is, never transcoded: `video/mp4` for `mp4` and
`m4v`, `video/quicktime` for `mov`, `video/webm` and `video/x-matroska`.
Whether a player can open the container is the player's to report. A range
answers `206`, as the audio's does. The ticket's URL is relative, like the
audio's: prepend the base URL you authenticated against, and refuse an
absolute or protocol-relative answer. Its lifetime is the audio ticket's, and
the audio, canvas and clip tickets do not open each other's routes.

Whoever may play the track may watch its clip, re-checked at every request
and every redemption. A track without a clip, one that is unavailable or not
yours, a clip deleted from the disk since the scan, and a ticket that is
expired, forged or of another kind all answer the same `404`. A ticket that
expires while a clip is paused answers `404` to the next range request: mint a
new one and resume at the clip's position, and conclude that the track has no
clip only when minting answers `404` too.

The Subsonic façade says nothing of a clip: a song keeps `isVideo="false"`.

## User-data mutations and idempotency

User data written through the native API and Subsonic façade uses the same
domain services. For every logical mutation, generate one UUID and keep it
stable across transport retries:

```text
X-WaveFlow-Operation-Id: OPERATION_UUID
X-WaveFlow-Device-Id: DEVICE_UUID
```

`X-WaveFlow-Device-Id` is optional, but when present it must belong to the
authenticated account. `X-WaveFlow-Operation-Id` is also optional; omitting it
makes the server generate an ID and therefore loses client-side replay safety.
Replaying the same operation and normalized intent is safe. Reusing an
operation ID for another target or payload returns `409` with code `conflict`.

Example playlist creation:

```bash
curl -X POST https://music.example.com/api/v2/playlists \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -H "X-WaveFlow-Operation-Id: OPERATION_UUID" \
  -H "X-WaveFlow-Device-Id: DEVICE_UUID" \
  -d '{"name":"Road trip","track_ids":["TRACK_UUID"]}'
```

Playlist updates remove zero-based positions first, then append `add`:

```json
{
  "name": "Road trip 2026",
  "comment": null,
  "public": false,
  "remove_indexes": [3, 1],
  "add": ["TRACK_UUID"],
  "clear": ["comment"]
}
```

Omitting an optional field leaves it unchanged. To erase a playlist comment,
name `comment` in `clear`. Shares use the same rule for `description`,
`expires_at` and `max_visits`.

A playlist holds a track as many times as it is given, in one request or
across several ([RFC-020](../rfcs/RFC-020-playlists-and-shares.md) decision 1), so
a position is the only way to say which copy goes. **A position in
`remove_indexes` is a position in the list the playlist answers**, which leaves
out the tracks the account cannot currently read — a file gone from disk, a
library it left. Those entries are kept, and come back with the track.

**Adding a set of tracks.** Three routes behind an "add to a playlist" window,
each taking `{"track_ids": [...]}`, 10,000 at most:

| Route | What it does |
| ----- | ------------ |
| `POST /api/v2/playlists/membership` | Answers `[{"playlist_id", "held"}]`: how many of the tracks each of the caller's own playlists holds, each counted once. A playlist that holds none is left out. A read: a `read` token may ask it |
| `POST /api/v2/playlists/{id}/add-missing` | Appends the tracks the playlist does not hold, in the order given, and answers them as `{"added": [...]}`. `added` is empty when the playlist held them all, and `null` for a request whose `X-WaveFlow-Operation-Id` was already applied |
| `POST /api/v2/playlists/{id}/remove-tracks` | Removes every entry of the tracks, repeats included, and answers the tracks that went as `{"removed": [...]}`: not one the playlist did not hold, nor one it keeps because its file is gone. `null` for a request already applied, as above. Given what `added` answered, it takes an addition back |

The `add` of a `PATCH` is another verb: it appends every track it is given, a
second copy included.

**Public playlists.** `"public": true` makes a playlist readable by every other
account (decision 2). Another account reads it **through its own libraries**: a
track in a library it is not a member of is not listed, and nothing in the
answer names it. Only the owner may change or delete it; anyone else is answered
`404`, as for a playlist that does not exist. Every playlist carries `owner_id`
and `owner_username`. `GET /api/v2/playlists` lists the caller's own;
`GET /api/v2/playlists?include_public=true` adds everyone else's public ones
after them. `GET /api/v2/playlists/{id}` and its export answer a public playlist
to any account.

**Counted listings.** Every listing carries each playlist's tracks, which for
an account with long playlists is megabytes to learn their names. Add
`summary=true` to either form and each playlist comes without `songs`, with
`song_count` and `duration_ms` instead: the entries the caller can play,
counted by the rule that resolves them, so a summary agrees with the playlist
it opens onto. A track listed twice counts twice. Read the tracks of the one
the reader opens with `GET /api/v2/playlists/{id}`.

```bash
curl "https://music.example.com/api/v2/playlists?include_public=true&summary=true"   -H "Authorization: Bearer ACCESS_TOKEN"
```

**Covers.** Every playlist payload, listed or opened, counted or whole,
carries `cover_version`, and `GET /api/v2/playlists/{id}/cover` answers the
image: a 640×640 JPEG composed from the covers of the playlist's first albums,
as the desktop application composes one. One cover fills it, two and three
stand side by side, four make a 2×2 grid in the playlist's order.

The covers are the first four distinct ones among the entries **the caller is
shown**, so the same public playlist is one image to its owner and another to
an account that reaches fewer of its libraries, and a sleeve from a library
the caller is not a member of is never in it. `cover_version` names that
image: it changes when the image would, it is the route's `ETag`, and it is
`null` when no entry the caller is shown has a cover. The route then answers
`404`, as it does for a playlist the caller may not see, and a client draws
its own placeholder without asking. A cover whose file the server can no
longer read is left out of the image, which is then answered `no-store` and
without an `ETag`; when none can be read the route answers `404` although a
version is named. Key a local copy by the playlist and its
`cover_version`, and send `If-None-Match` to revalidate one for a `304`.

```bash
curl "https://music.example.com/api/v2/playlists/PLAYLIST_ID/cover"   -H "Authorization: Bearer ACCESS_TOKEN" -o cover.jpg
```

The image is composed when it is first asked for and kept in the transcode
cache (`data/transcode-cache`), under the same size ceiling as the encodes:
nothing is stored on the playlist, and a cover the cache prunes is composed
again. A smart playlist has no cover: a listing does not evaluate its rules.

### Playlists from another player

`POST /api/v2/playlists/import` takes **the file itself as the body** — not
JSON. The encoding of a playlist file is part of the problem (`.m3u` is
frequently not UTF-8), so the bytes have to arrive as bytes; a JSON envelope
would have forced the caller to decode them first, which is the one decision it
cannot make correctly. A byte-order mark names the encoding (UTF-8, UTF-16 LE or
BE); otherwise the server reads UTF-8 when the bytes are UTF-8 and recognises
the encoding from the bytes when they are not — GB18030, Big5, Shift_JIS,
EUC-KR, Windows-1252 and the like — and **says which it used** in the response,
as the encoding's WHATWG name in lower case (`utf-8`, `utf-16le`, `shift_jis`,
`windows-1252`…). A GB18030 file is reported as `gbk`: the detector never
names GB18030, and the GBK decoder is the GB18030 one, so the text is read in
full under either name.

```bash
# What it would do, without doing it
curl -X POST "https://music.example.com/api/v2/playlists/import?dry_run=true" \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: audio/x-mpegurl" \
  --data-binary @"Evening.m3u"

# And the import, under a name of your choosing
curl -X POST "https://music.example.com/api/v2/playlists/import?name=Evening" \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: audio/x-mpegurl" \
  --data-binary @"Evening.m3u"
```

The answer is a report, and reading it is the point:

```json
{
  "playlist": { "id": "...", "name": "Evening", "songs": [] },
  "name": "Evening",
  "encoding": "windows-1252",
  "entries": 11,
  "resolved": 8,
  "unresolved": [
    { "line": 10, "entry": "common.flac", "title": null, "reason": "ambiguous" }
  ]
}
```

**`unresolved` is not an error list to ignore.** An import that silently
produced a shorter playlist would leave nobody able to tell that a third of a
collection stayed behind, so every entry the catalogue could not place comes
back with its line in the file, its text as written and one of four reasons:

| `reason` | What it means |
|---|---|
| `no-match` | No path and no credit in this catalogue matched. A track in a library the account cannot see answers this too — identically to one that does not exist. |
| `ambiguous` | Several tracks matched and nothing in the entry chooses between them. |
| `not-a-path` | The target is not a path into a library — a web radio, most often. |
| `duplicate` | No longer produced: a file naming a track twice is imported with both copies (RFC-020). Listed because it stays in the schema. |

`dry_run=true` answers the same report and creates nothing, which is what lets
a client show the losses before they happen: it answers `200` with
`"playlist": null`, where a real import answers `201`.

**How an entry is matched.** A playlist entry is a path relative to wherever
the file lived, or absolute on a filesystem that is not the server's, or
Windows-shaped with backslashes, or a percent-encoded `file://` URL. All four
shapes reduce to segments, and what they share with a stored path is a trailing
run of them — so the file name selects the candidates and the deepest agreement
on the parent folders decides between them. Comparison folds ASCII case, like
every other catalogue match. An entry no path matches gets one last rung: its
`#EXTINF` credit, matched as `Artist - Title` against the catalogue, exactly
and only when it names exactly one track.

`name` wins over the file's own `#PLAYLIST` directive; with neither, the
request is refused (`422`) rather than storing a nameless playlist.
`library_id` narrows resolution to one library. A file naming more entries than
a playlist may hold (10 000) is refused before any of the reads.

`GET /api/v2/playlists/{id}/export` is the other direction, and **the one
`/api/v2` route that does not answer JSON**: the resource is a file, so
wrapping it in an envelope would make every consumer unwrap it before writing
it to disk. It answers an extended `.m3u8` — UTF-8, `#EXTM3U`, `#PLAYLIST`,
one `#EXTINF` and one library-relative path per track — with a
`Content-Disposition` naming the playlist. Errors still answer JSON.

```bash
curl "https://music.example.com/api/v2/playlists/PLAYLIST_UUID/export" \
  -H "Authorization: Bearer ACCESS_TOKEN" -OJ
```

What this server writes, this server reads: an exported playlist re-imports
with nothing unresolved, which is asserted rather than assumed — including for
the two names the format cannot carry naively. A path is written with a `./`
prefix and its `%` escaped as `%25`, because a line beginning with `#` is a
directive by the format's own definition — a track called `#1 Hit.flac` at a
library's root would otherwise be read back as a comment and vanish without
being reported — and an unescaped `%` would come back percent-decoded.

Other user-data routes:

| Purpose | Routes |
|---|---|
| Playlists | `GET/POST /api/v2/playlists`, `GET/PATCH/DELETE /api/v2/playlists/{id}` |
| Playlist files | `POST /api/v2/playlists/import` (the file as the body), `GET /api/v2/playlists/{id}/export` |
| Favorites | `GET /api/v2/favorites`, `PUT/DELETE /api/v2/favorites/{track|album|artist}/{id}` |
| Ratings | `GET /api/v2/ratings`, `PUT /api/v2/ratings/{track|album|artist}/{id}` with `rating` 0–5 |
| Playback activity | `POST /api/v2/scrobbles`, `GET /api/v2/history`, `GET /api/v2/now-playing` |
| Queue | `GET/PUT /api/v2/queue` (`track_ids` allows repeated tracks; maximum 400; optional `revision`, see below) |
| Shares | `GET/POST /api/v2/shares`, `PATCH/DELETE /api/v2/shares/{id}` (1–400 tracks, repeats allowed; optional `max_visits` ≥ 1) |

`POST /api/v2/scrobbles` takes `submission: false` for a track that starts
playing, and `submission: true` for a listen that counts. The first makes the
track the account's entry in `GET /api/v2/now-playing` (and Subsonic
`getNowPlaying`), replacing the one before; a listen leaves it as it is, for
the track still playing or for one delivered late. An entry is answered for
the track's duration and a minute's margin from the last `submission: false`
received, ten minutes when the duration is not known. That window counts from
the announcement, not from what has been played: pauses adding up to more than
the minute's margin end the entry before the track does. A client should
therefore send `submission: false` again each time playback resumes; doing so
only moves the entry's end forward.

A track whose file is gone is not found to a write any more than to a read: a
favourite, a rating, a bookmark or a scrobble on it answers `404` and writes
nothing, and so do a favourite or a rating on an album whose files all went.
What was written before stays, and comes back with the files under the same
identifier, so `GET /api/v2/favorites` and `GET /api/v2/ratings` keep listing
it. `PUT /api/v2/queue` is the exception: it saves the queue without the
tracks that went, and drops the current track and its position if it is one
of them. An id that was never a track is still `404`. A replay is not a new
write: the same mutation sent again with the `X-WaveFlow-Operation-Id` of one
that succeeded before the files went answers as that one did, since the
replay is recognised before availability is checked.

A scrobble's `404` carries the code `track_not_found`, whether the track never
was, is gone, or is in a library the account is not a member of. A client that
queues its listens may drop the listen then. The code speaks of now, though: a
track whose file comes back, or whose library the account joins again, takes
listens again under the same identifier, as long as the catalogue still holds
it. Once a purge has deleted it for good, a file that comes back is a new track
with a new identifier. A client may therefore keep the listen a few days
before dropping it, with no promise that it will be taken. On a `404` with any
other code, or with no JSON body, keep the listen: the path may not be served
(a proxy that does not forward it, a server without the route), and a server
before 2.6.0 answers `not_found` whether the track or the path is missing.

**The queue carries a revision**
([RFC-033](../rfcs/RFC-033-external-workers.md) decision 8), so that a write
can name the queue it replaces and a device's queue sent late cannot erase the
one another device left. `GET /api/v2/queue` answers it as `revision`, a
counter that every write of the queue moves by exactly one, from whichever
surface: this route, the web client and Subsonic's `savePlayQueue` alike. An
account with no queue is answered `null`, and that is revision `0`; the first
queue saved is `1`, and so is a queue saved before the revision existed. A
queue cleared by a write is not `null`: it is an empty queue at its own
revision.

`PUT /api/v2/queue` takes an optional `revision`, the revision of the queue the
write replaces:

- **Named and current**: the queue is replaced, and its revision is now one
  more than the one named, so the client knows what to name next without
  reading again.
- **Named and moved**: nothing is written, and the answer is `412` with the
  code `queue_revision_moved`. Read the queue again and decide what to write:
  the other device's queue is what is stored now.
- **Not named**: the write replaces whatever is stored, as every write did
  before the revision existed. DSub, Symfonium and the other Subsonic clients
  go on as they did.

A client that holds writes while offline names, in each, the revision it
holds when it **sends** it, never one it predicts from a write still waiting:
another device's write takes the very next number, and a predicted revision
would then match it. After a `412`, the writes queued behind the refused one
were built on a queue that is no longer there. A negative `revision` is
`422`.

A replay, the same `X-WaveFlow-Operation-Id` sent again with the same body,
answers what the first answered, `204`, although its own write has since moved
the revision past the one it names; the precondition is checked only for an
operation the server has not seen. The same operation id with another
`revision` is another request, `409 conflict`. A write refused with `412` is
not recorded, so its operation id is free for the write the client decides on
instead. The journal's `queue` event carries the revision the write left, in
`payload.revision`.

`POST /api/v2/shares` returns the bearer URL at creation and on an authenticated
idempotent replay. Later list, snapshot and update responses omit it; only its
hash is stored. Preserve the first response if the URL must be shown again.
(Subsonic's `getShares` hands the owner the URL on every read, derived again
from the instance key: see the 2026-10-28 amendment of RFC-020.) Public access uses `GET /share/{token}` and needs no account credential.

What `/share/{token}` answers depends on who asks
([RFC-020](../rfcs/RFC-020-playlists-and-shares.md)):

- **A browser** — a request whose `Accept` names `text/html` — is handed the web
  client, which plays the share. That costs no visit, so a link preview never
  spends one.
- **Anyone else** gets the JSON document: `id`, `description`, `expiresAt`,
  `visitCount` and `tracks`. **That request is the visit**, counted once. A
  share that has expired, been deleted or reached its `max_visits` answers
  `404`.
- Each track's `streamUrl` carries a `visit` pass valid for twelve hours. Use
  it as given: a stream address without it answers `404`. Streaming counts no
  visit, and stops at once if the share is deleted or expires. The stream
  takes `format=mp3` for MP3 at 192 kbit/s and otherwise serves the original;
  any other parameter answers `400`.

## Synchronization

Start or recover from a full snapshot:

```bash
curl https://music.example.com/api/v2/sync/snapshot \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

Persist the returned `cursor`, then page changes in ascending order:

```bash
curl "https://music.example.com/api/v2/sync/changes?after=CURSOR&limit=100" \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

Apply every event idempotently, advance to `next_cursor`, and continue while
`has_more` is true. Limits are 1–500. After durable local application, ACK the
device cursor:

```bash
curl -X PUT https://music.example.com/api/v2/sync/ack \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"device_id":"DEVICE_UUID","cursor":CURSOR}'
```

`GET /api/v2/sync/socket?after=CURSOR` upgrades to a Bearer-authenticated
WebSocket. A text frame is only a wake-up notice:

```json
{"cursor": 1234}
```

Always fetch `/sync/changes` after a notice. The server sends Ping frames every
30 seconds and closes a connection that does not answer before the next
heartbeat. At each heartbeat, and before each notice, it also checks that the
credential the socket was opened with still authenticates. Once the session
is signed out or revoked, the API token revoked or expired, or the account
disabled or deleted, the socket ends with close code `1008`. When the server
could not check at all (its database did not answer), it ends with `1011`
instead, which says nothing about the credential. Either way, reconnect once:
an upgrade answered `401` is what means signing in again. A refresh does not
end the socket, since the session goes on. If changes returns `409` with `code=cursor_expired`, discard the
local projection, obtain a new snapshot and resume from that snapshot's cursor.
Do not confuse it with `code=conflict`.

## Bookmarks

One playback position per account and track, for audiobooks and long-form
listening. `GET /api/v2/bookmarks` lists them, most recently changed first.
`PUT /api/v2/bookmarks/{track_id}` takes `{"position_ms": 180000,
"comment": "chapter two"}`; `PUT` rather than `POST` because the track names
the resource, so calling it again **moves** the existing bookmark rather than
adding a second, and omitting `comment` clears it rather than keeping the old
one. `DELETE /api/v2/bookmarks/{track_id}` succeeds whether or not a bookmark
was there: the caller asked for the track to carry none, and it does not.

A bookmark on a track that has become unavailable, or in a library the
account has lost, stops being listed rather than being returned pointing at
nothing. These are the same domain methods behind the Subsonic
`getBookmarks`/`createBookmark`/`deleteBookmark`, so the two surfaces cannot
disagree, and bookmarks reach `/api/v2/sync/changes` under the `bookmark`
entity type like every other piece of user data.

**An episode of a podcast** takes a bookmark by the same `PUT` and `DELETE`,
under its own id. It is read back as `position_ms` on the episode, and is
neither in `GET /api/v2/bookmarks` nor in the synchronization journal. Heard to
the end, its place is its `duration_ms` exactly: show it as finished and play
it from the start. `getBookmarks` leaves such an episode out. A place past
`duration_ms` is not an end: the file is longer than its feed says.

## Internet radio

One list of stations per account. `GET /api/v2/radio-stations` lists them by
name; `POST /api/v2/radio-stations` takes
`{"name": "Radio Nova", "stream_url": "https://nova.example.org/live",
"homepage_url": null}` and answers `201` with the station.
`GET`, `PUT` and `DELETE /api/v2/radio-stations/{station_id}` read, replace
and remove one; a station belonging to another account answers `404`, like
everything else that is not yours.

**`PUT` and not `PATCH`, deliberately.** The body carries every field, so
leaving `homepage_url` out clears it. That is what the Subsonic
`updateInternetRadioStation` does — it requires the name and the address on
every call — and both surfaces are the same domain method, so an absent field
cannot mean two different things depending on the door.

**`image_url` is the one exception, and for the same reason turned around.**
A station may carry an image address, validated as `homepage_url` is. The
protocol has no image parameter, so a Subsonic edit says nothing about it; for
renaming a station in a Subsonic client not to take its image away, an absent
`image_url` leaves the image as it is, on `PUT` too. `null` or a blank value
clears it. The server fetches the image **once**, when it is set or changed
(an address already stored, with its image held, is not fetched again), into
the artwork store, and answers `artwork_hash` — read it from
`/api/v2/artwork/{hash}` like any cover, which serves it to the station's own
account only. A fetch that fails keeps `image_url` with `artwork_hash: null`;
saving the station again with the address retries it. Subsonic's
`internetRadioStation` is unchanged and carries no `coverArt`.

**The server never connects to a station's stream.** The address is validated as
absolute `http` or `https`, stored as typed and handed back; the player is
what reaches the station. That is the whole security answer for the feature: a
station is a URL somebody supplies, and a server that fetched one would be a
request forger pointed at whatever it can reach. Two consequences worth
designing for:

- A clear-text station cannot play on a page served over HTTPS. The browser
  refuses it as mixed content, and nothing the server could do changes that;
  the web client says so before the address is saved.
- A station that is offline fails in the player, not in a response. The server
  has no way to know, and will not pretend to.

An address that is not absolute `http`/`https` answers `422`, as does a blank
name. A **blank `homepage_url` means none**: `""` and an absent field both
clear it, because a form with the box left empty sends one or the other and
means the same thing by both. The stream address is required and gets no such
reading. A ceiling of 500 stations per account answers `409`: the request is well
formed and the collection is full.

Stations are account configuration rather than playback state, so they sit
beside the API tokens and the scrobbling links and **do not appear in
`/api/v2/sync/changes`**. The journal's `entity_type` vocabulary is
CHECK-constrained, and admitting a new one is a contract change the desktop
client has to be ready for.

### The radio directory

With `WAVEFLOW_RADIO_DIRECTORY` on, stations can be found on
[radio-browser.info](https://www.radio-browser.info) rather than typed. **The
server asks the directory, never the client**, so the directory sees the
server and the client needs no access to another host.

- `GET /api/v2/radio/directory` answers `{"enabled": true}` or `false`, and
  asks the directory nothing: read it to decide whether to show the directory
  at all.
- `GET /api/v2/radio/directory/stations` answers a page of 50,
  `{"stations": [...], "has_more": true}`. Every parameter is optional and they
  combine: `order` (`popular`, the default, or `trending`), `tag` (a genre,
  matched exactly), `country` (ISO 3166-1 alpha-2), `q` (text in station
  names, at most 100 characters) and `offset` (at most 1,000). A value the
  directory would not understand answers `422` before it is asked anything.
- `GET /api/v2/radio/directory/tags` and `/countries` list what the filters
  take, most stations first.
- `POST /api/v2/radio/directory/stations/{directory_id}` adds the directory's
  station to the account's list and answers `201` with the station, exactly as
  `POST /api/v2/radio-stations` would — the same ceiling, `409`, and the image
  fetched once. `404` when the directory has no such station. The body is
  optional: `{"stream_url": "..."}` names the address the client showed, and
  the station is added with that address or not at all — `412`
  (`radio_directory_station_changed`) when the directory now gives another,
  and the client lists the station again before offering it.

A directory station carries the directory's `id`, `name`, `stream_url`,
`homepage_url`, `image_url`, `country_code`, `tags`, `codec`, `bitrate` and
`hls`. It is listed only if a station could be saved with its name and its
address, so adding one does not fail on what it carries; `has_more` says the
directory had more, not how many were shown. Its image is **not** fetched while
browsing — a client shows its own symbol — and `hls: true` marks a stream not
every browser plays: a client asks its own player before offering it. Off, or
when the directory does not
answer, every route but the first answers `503`
(`radio_directory_unavailable`). Answers are kept by the server for a while, so
paging back and forth asks the directory nothing again. What is not kept is a
question to the directory, and **an account may send it 200 an hour**: past
that, a search or an add that would ask answers `429`
(`radio_directory_budget_spent`), while what the server already holds is still
answered.

### The podcast directory

With `WAVEFLOW_PODCASTS` on, a show can be found in the iTunes podcast
directory rather than by a pasted feed
([RFC-034](../rfcs/RFC-034-podcast-directory.md)). **The server asks the
directory, never the client**, and these routes are every enabled account's:
the reads take a reading credential, the subscription a writing one, and none
asks for an administrator.

- `GET /api/v2/podcasts/directory` answers
  `{"available": true, "country": "us", "genres": [1301, ...]}` and asks the
  directory nothing. It answers while podcasts are off too, with
  `available: false`; every other route here then answers `404`.
- `GET /api/v2/podcasts/directory/search?term=` answers `{"shows": [...]}`, up
  to 200. `term` is one line of at most 100 characters; nothing to search for
  is a `422`.
- `GET /api/v2/podcasts/directory/chart` answers the chart of the instance's
  country, and `?genre=` narrows it to one of the status route's genres; any
  other value, a number or not, is a `422`. The country is the instance's and no parameter names
  another.
- `GET /api/v2/podcasts/directory/shows/{id}/artwork` answers the show's
  picture, fetched by the server and kept in memory. `404` for a show the
  server did not list, one whose picture is not on the directory's image host,
  and while `WAVEFLOW_REMOTE_ARTWORK` is off.
- `POST /api/v2/podcasts/directory/shows/{id}/subscription` subscribes, for
  everybody on the server, and takes no body. `201` with the new channel, or
  **`200` with the channel that already follows the show**: a show already
  followed is never an error, whatever is full.

A show carries `id`, `title`, `author`, `genre_id`, `episode_count`,
`explicit`, `has_artwork` and `channel_id`, the channel when the instance
already follows it. **Never its feed address**: the server holds it, and a show
is subscribed by its `id`. `episode_count` and `explicit` are `null` when the
directory did not say, which is a chart whose lookup failed; they are not
`0` and `false`.

What a route refuses with says whether waiting helps:

| Status | `code` | Meaning |
| --- | --- | --- |
| `429` | `podcast_directory_busy` | The instance's fifteen requests a minute are spent |
| `429` | `podcast_directory_budget_spent` | The account's six questions a minute are spent |
| `429` | `podcast_subscriptions_spent` | The account's twenty subscriptions an hour are spent |
| `429` | `podcast_subscriptions_hour_spent` | Accounts that are not administrators added sixty channels this hour |
| `429` | `podcast_subscription_busy`, `podcast_directory_pictures_busy` | Too many feeds, or pictures, are being fetched at once |
| `409` | `podcast_list_full` | The instance follows 500 channels |
| `409` | `podcast_accounts_share_full` | Accounts that are not administrators hold their 250 |
| `409` | `podcast_account_full` | This account holds its 50 |
| `409` | `conflict` | The directory said the show has another feed while this one was fetched, and nothing was stored; asking again subscribes to the feed it has, as one more of the account's subscriptions this hour: past the twentieth it answers `429 podcast_subscriptions_spent` |
| `422` | `feed_rejected` | The show's feed could not be fetched or read; `reason` says why, as for a pasted feed |
| `502` | `podcast_directory_unreached` | The directory did not answer, or answered something unreadable |

Every `429` carries `Retry-After`. A `409` carries none: a full list has room
only once an administrator removes a channel, and a `conflict` may be asked
again at once. The bounds on subscribing apply to an account
that is not an administrator: an administrator's subscription is held to the
500 alone, and waits for no feed slot. The bounds on asking apply to every
account, administrators included: the instance's fifteen requests, the
account's six questions, the pictures fetched at once. What the server
already holds is answered without counting: the same search within ten
minutes, the same chart within six hours. A chart whose lookup failed is the
exception: it is kept as long, but reading it again a minute later tries the
lookup again, which is a question like any other. A question refused for want
of a slot (`podcast_directory_busy`) is not counted against the account.
**Subscribing downloads no episode.** An episode plays once the server holds
a copy of it, and who may have one made is the next section.

### A podcast episode downloaded, and its copy given back

An episode is played from the server's copy, and any enabled account may have
one made ([RFC-035](../rfcs/RFC-035-podcast-downloads-for-every-account.md)).
Both routes take a writing credential.

- `POST /api/v2/podcast-episodes/{id}/download` queues the download and
  answers `202` at once; the episode's `status` moves to `downloading`, then to
  `completed` or `error`. **An episode already stored or on its way answers
  `202` and costs the caller nothing.** That is what the server's list says,
  not what its disk holds: a stored episode whose file has gone missing is
  not fetched again until its copy has been given back.
- `DELETE /api/v2/podcast-episodes/{id}/download` gives the copy back: the
  file is removed and the episode is `new` again, **still in the list**, for
  anybody to ask for. `204`. It is not `DELETE /api/v2/podcast-episodes/{id}`,
  which stays an administrator's and marks the episode `deleted` for
  everybody: a refresh does not bring it back, and only an administrator
  asking for its download again does. Either answers `503` when the file
  could not be removed, and has then changed nothing.

**A client shows its buttons from the episode, and works nothing out.** Every
episode carries, for the caller:

| Field | Meaning |
| --- | --- |
| `can_download` | The caller may ask for this episode to be downloaded |
| `can_remove_download` | The caller may give this episode's copy back |
| `downloaded_bytes` | What has arrived of the file, while this episode is the one being downloaded; absent otherwise |
| `download_total_bytes` | How large the host said the file is, beside `downloaded_bytes`; absent when it did not say |
| `requested_by_me` | The caller asked for the download that stored it, is running or failed. Never who did |

`downloaded_bytes` and `download_total_bytes` are how far a download has
got, for a bar or a percentage. One download runs at a time, and the episode
whose turn it is carries them from then until it is stored or has failed.
So of the episodes that are `downloading` at most one carries them, and the
others have, as a rule, not had their turn. Their absence says that there
is no measure, not why: an episode whose end the server could not record
stays `downloading` without them until it is given back or the server
starts again. The figures
are the server's own count, kept in memory; read the episode again to
follow them.

An administrator may do both with any episode. Any other account:

- asks only for an episode of **a channel the podcast directory knows**. A
  channel added by its feed address may be a private feed, and its episodes
  stay its administrator's to choose: asking answers `404`, as it always did,
  until somebody subscribes to that show from the directory;
- is never given back an episode an administrator deleted: `404`;
- gives back only what it asked for while it was not an administrator.
  `requested_by_me` alone does not say so, which is why `can_remove_download`
  exists: an administrator demoted since still asked, and may no longer.

`GET /api/v2/podcasts` gains `downloads`, for the caller:
`{"allowed": true, "used_bytes": 0, "limit_bytes": 2147483648}`. `used_bytes`
and `limit_bytes` are the account's own share and are absent for an
administrator, whom no share holds. `allowed` is `false` when the operator
closed these downloads, and every episode's `can_download` is then `false`
for such an account.

What the download route refuses an account that is not an administrator with:

| Status | `code` | Meaning |
| --- | --- | --- |
| `409` | `podcast_download_share_full` | The episodes this account had stored fill its share (2 GiB by default) |
| `409` | `podcast_downloads_share_full` | Those of all such accounts fill theirs (10 GiB by default) |
| `429` | `podcast_downloads_busy` | The account has two episodes waiting or running, or such accounts have ten together |
| `429` | `podcast_downloads_hour_spent` | The account queued ten downloads this hour, whatever became of them |
| `404` | `not_found` | No such episode, one of a channel added by its feed, one an administrator deleted, or downloads closed to such accounts |

A `429` carries `Retry-After`; a `409` carries none, since only giving a copy
back makes room. An episode's size is not known before it is fetched, so a
share can also stop a download as it arrives: the episode then ends in `error`
with `share_exceeded`, beside `quota_exceeded` for the instance's quota. One
download runs at a time for the whole server; an administrator's goes ahead
of the others', and after two of administrators' the next is another
account's.

## External scrobbling

A listen recorded by `POST /api/v2/scrobbles` can also be forwarded to
ListenBrainz, Maloja or Last.fm. Nothing leaves the server until two things are
true at once: the operator has declared a destination, and the account has
authorised one.

**The operator names instances; the account picks a name.** A base URL is a
deployment setting and never a member's, so a client never sends one.
`GET /api/v2/scrobble-destinations` publishes what this server knows:

```json
[
  { "provider": "listenbrainz", "destination": "default", "available": true },
  { "provider": "maloja", "destination": "alice", "available": true },
  { "provider": "maloja", "destination": "bob", "available": true },
  { "provider": "lastfm", "destination": "default", "available": false,
    "unavailable": "browser_journey_needs_https" }
]
```

`unavailable` is a **case, not a sentence**, and it is present only when
`available` is `false`. It was finished English prose before 2026-09-15,
which every client printed verbatim — including one that ships in two
languages, so a French reader was told in English what to change in a
configuration file. The wording belongs to whoever is doing the telling. Two
cases, and both name something an operator can change:

| Case | What is missing |
| --- | --- |
| `no_application_configured` | `WAVEFLOW_SCROBBLE_LASTFM_API_KEY` and `_SECRET` are unset, so there is no Last.fm application to speak for. |
| `browser_journey_needs_https` | `WAVEFLOW_PUBLIC_URL` is not an `https` address, so there is nowhere to bring a browser back to. The command-line journey below needs no public address and still works. |

Treat an unrecognised case as "this server did not say why" rather than as a
blank: a server is free to be newer than the client reading it.

Several instances of one recipient are ordinary — Maloja self-hosts, and on a
household server everybody has their own. Addresses are never published: a
member does not need one, and no link stores one.

**Linking and unlinking** name the pair:

```bash
curl -X PUT https://music.example.com/api/v2/scrobble-links/maloja/alice \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"secret":"THE-API-KEY"}'
```

`PUT` because the instance names the resource: presenting a second token leaves
one link, not two. Listens already queued stay attached to the authorisation
they were queued under and are never submitted under the new one.
`DELETE /api/v2/scrobble-links/{provider}/{destination}` withdraws it and
succeeds whether or not anything was linked. There is no implicit default: a
path without an instance is refused rather than attached to the first one.

**Last.fm authorises instead of pasting**, because it hands out no secret a
person can hold. `POST /api/v2/scrobble-links/lastfm/authorize/{destination}`
answers where to send them and sets the cookie the return is checked against:

```json
{ "authorize_url": "https://www.last.fm/api/auth/?api_key=…&cb=…", "expires_in": 720 }
```

That answer also sets an `HttpOnly` cookie scoped to the return path, and the
return is refused without it. A client served from the same origin as the API —
the built-in web client is — needs nothing more. One served from a different
origin must make this call with `credentials: "include"`, or the browser will
drop the cookie and the journey will fail at its last step.

Send the browser to `authorize_url`. Last.fm brings it back to
`GET /api/v2/scrobble-links/lastfm/callback/{state}`, which finishes the link
and redirects to an address carrying no token. The journey lasts twelve
minutes, is good once, and needs both the address and the cookie — so it has to
be completed in the browser that opened it. It requires an operator's Last.fm
application and an `https` `WAVEFLOW_PUBLIC_URL`; without either, the
destination listing says so rather than letting a link fail later. Pasting a
session key to `PUT` still works, for a diagnosis.

**That `https` address is this route's requirement, not Last.fm's.** A server
without one can still link an account, from its own command line. Nothing comes
back to the server, so no public address is needed — only the application. The
listing keeps saying `available: false`, which is the truth about *this* API and
the reason it is worded as the journey's precondition.

```bash
waveflow-server scrobble authorize --actor admin --username listener --destination default
```

It prints an address to open and a request token to bring back. Open the
address as that account, approve it there, then hand the token to the second
command through **`WAVEFLOW_LASTFM_TOKEN`** — the variable `--token-env` names,
and which it can change.

The token goes through the environment for the reason an API token does: it is
a credential, and whoever exchanges it first is who the Last.fm session ends up
belonging to. So do not type it as `VAR=value command`, which puts it in the
shell history. Read it instead, which echoes nothing and records nothing:

```bash
read -rs WAVEFLOW_LASTFM_TOKEN && export WAVEFLOW_LASTFM_TOKEN
waveflow-server scrobble exchange --actor admin --username listener --destination default
```

```powershell
$env:WAVEFLOW_LASTFM_TOKEN =
  (Read-Host -AsSecureString | ConvertFrom-SecureString -AsPlainText)
waveflow-server scrobble exchange --actor admin --username listener --destination default
```

`ConvertFrom-SecureString -AsPlainText` needs PowerShell 7 or later, as the API
token recipe above does. These are two ways and not the way: a secrets manager
or a sourced-then-deleted file serve as well, which is why the command prints
the token and names the variable rather than prescribing either.

**What a link reports is a state, never an echo.**

```bash
curl https://music.example.com/api/v2/scrobble-links \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

```json
[{ "provider": "maloja", "destination": "alice", "health": "degraded",
   "pending": 12, "retrying": 3, "uncertain": 1,
   "oldest_pending_at": 1757000000000, "last_success_at": 1756990000000,
   "last_failure": "rate_limited" }]
```

`healthy` cannot mean "the token is still good": a valid link with three
thousand listens waiting since this morning is broken in every sense that
matters. `degraded` says the link answers but the queue is not moving — an
ambiguous listen waiting for a person, or the oldest wait past the configured
threshold. `broken` is a refused credential, or a destination this server can no
longer reach under the name the link was made against.

**An ambiguous listen is answered by its owner, not by the server.** A
submission whose fate is unknown — the connection broke after the request left —
is never retried automatically: a duplicate in a public listening history is
worse than a gap, and only the person can weigh that.

| Purpose | Routes |
|---|---|
| Listed | `GET /api/v2/scrobble-queue/uncertain` |
| Thrown away | `DELETE /api/v2/scrobble-queue/uncertain/{entry_id}` |
| Sent again | `POST /api/v2/scrobble-queue/uncertain/{entry_id}/retry` |

```json
[{ "id": "8f0e…", "provider": "maloja", "destination": "alice",
   "played_at": 1757000000000, "attempts": 1,
   "last_failure": "ambiguous", "updated_at": 1757000000500 }]
```

An entry names the **pair**, because the recipient alone does not identify
where the listen may already be: a household server carries several instances
of one destination, and a person cannot weigh a duplicate without knowing which
of their profiles would hold it.

It carries no title and no artists — what this API publishes is a state, never
an echo of what was heard. `played_at` is what identifies the listen to a
person, and it is the same instant `GET /api/v2/history` reports for that play,
so a client resolves the track by matching the two. Two plays at one instant
match nothing: guess there and the question is put about the wrong listen.

`last_failure` is `ambiguous` when the adapter could not tell whether the
submission arrived, and `interrupted` when a previous process left the row
claimed and this one recovered it. Those are the only two an entry in this
listing can carry.

Retrying is granted **once** per entry and returns the new entry's id. The
ambiguous one stays in the record exactly as it happened: erasing it would
falsify the only trace explaining why the destination may hold the listen
twice. A second call answers `404`, and so does an entry belonging to somebody
else — once the single acceptance is spent, the entry stops being findable at
all.

Finished entries — sent, rejected, abandoned, cancelled, discarded — are kept
for thirty days by default and then purged. Entries still waiting, and ambiguous
ones nobody has answered, are never purged.

## Administration and scans

Admin Bearer tokens can manage:

| Purpose | Routes |
|---|---|
| Users | `GET/POST /api/v2/admin/users`, `PATCH/DELETE /api/v2/admin/users/{username}` |
| Subsonic credential | `PUT/DELETE /api/v2/admin/users/{username}/subsonic-credential` |
| Libraries | `GET/POST /api/v2/libraries` |
| A library's name, folder and links setting, and its deletion | `GET /api/v2/libraries/{library_id}/settings`, `PATCH/DELETE /api/v2/libraries/{library_id}` |
| Membership | `PUT/DELETE /api/v2/libraries/{library_id}/members/{user_id}` |
| Scans | `POST /api/v2/libraries/{library_id}/scans`, `GET /api/v2/scans/{scan_id}`, `GET /api/v2/scans/{scan_id}/events` |
| API tokens | `GET/POST /api/v2/admin/users/{username}/tokens`, `DELETE /api/v2/admin/users/{username}/tokens/{token_id}` |

An account manages **its own** clients without any of this, and changes or
switches off **its own** Subsonic password: see
[its own clients](#its-own-clients) and
[its own Subsonic password](#its-own-subsonic-password) below.

Starting a scan needs more than membership. A scan walks the owner's files and
takes the instance's write lock, so `POST /api/v2/libraries/{library_id}/scans`
is reserved to the `owner` and `manager` roles; a `listener` gets `404`, the
same answer as for a library that does not exist. Reading the catalogue is
unaffected.

A library's lifecycle ([RFC-021](../rfcs/RFC-021-library-lifecycle-and-scan.md)
decision 5) splits the same way. `PATCH /api/v2/libraries/{library_id}` with a
`name` is open to the library's owner; with a `path` or `follow_links` it needs
an administrator on an administrative credential, and it queues a scan whose id
it answers. `watch` and `accepts_uploads` are an administrator's too, and queue
nothing; `accepts_uploads` opens the library to uploaded files
([RFC-008](../rfcs/RFC-008-receiving-a-file.md)) or closes it, and `GET
/api/v2/libraries/{library_id}/settings` answers it. Opening a library, or
moving an open one, first tries its folder
([RFC-036](../rfcs/RFC-036-received-files-filing-and-duplicates.md) decision
1): where the server cannot write, the whole edit is refused with `422
library_not_writable` and nothing is saved. `file_from_disk` is the owner's,
like the name: while it is on, which is the default, every scan that completes
files the library's unfiled tracks into filed folders that mirror their folders
on disk, then the received tracks where their album is or under `<album
artist>/<album>` (decisions 2 and 3), and a track uploaded is filed at its
commit. Every member reads it on the library, and
`POST /api/v2/libraries/{library_id}/folders/from-disk` stays for a library
that has it off. `DELETE` is an
administrator's, and its body must carry
`{"confirm": "<the library's current name>"}` or nothing is deleted (`422`).
Every one of them answers `409` while the library is being scanned, except a
`PATCH` that changes only the name, `accepts_uploads` or `file_from_disk`,
which change nothing of the walk.

The tracks a library's scans can no longer find are listed, oldest first and
with what purging each would cost, by
`GET /api/v2/libraries/{library_id}/unavailable-tracks`, and purged by
`POST /api/v2/libraries/{library_id}/unavailable-tracks/purge` with
`{"track_ids": […]}` or `{"all": true}`. Both are for the library's owners,
managers and administrators. A purge can be taken back while the operator's
grace window lasts (`WAVEFLOW_PURGE_GRACE_HOURS`, a week by default): the
purge answers `restorable_until`, the tracks leave the listing at once,
`GET /api/v2/libraries/{library_id}/purged-tracks` lists them, and
`POST /api/v2/libraries/{library_id}/purged-tracks/restore` with the same body
puts them back. Once the window has passed, or at once when it is `0`, the
deletion is final (RFC-021 decision 4).

A scan job also says what its walk left out: `excluded` (built-in exclusions
and `.waveflowignore`) and `skipped_links` (symbolic links not followed).
| FFmpeg status and transcode headroom | `GET /api/v2/transcode/status` |
| Library change feed | `GET /api/v2/libraries/{library_id}/events` |

Creating a library starts its first scan and returns both `library_id` and
`scan_id`. The scan event route uses Server-Sent Events and still requires the
Bearer token — so `EventSource`, which sends no headers, cannot open it; read
the response body of a `fetch` instead.

**Both of its frames carry the same object**, the one
`GET /api/v2/scans/{scan_id}` answers: an opening `snapshot` event, then a
`progress` event per step. A watcher replaces what it holds and never has to
tell the two apart.

```text
event: snapshot
data: {"id":"…","library_id":"…","status":"running","total_files":164,"processed_files":0,
       "added":0,"updated":0,"moved":0,"skipped":0,"unavailable":0,"errors":0,
       "excluded":0,"skipped_links":0,"current_path":null,"message":null}

event: progress
data: {"id":"…","library_id":"…","status":"running","total_files":164,"processed_files":61, …}
```

Builds before 2026-09-15 sent a different object for `progress`, naming
those same three fields `scan_id`, `total` and `processed` while the ten
counters beside them kept their names. A client bound to the snapshot therefore
showed its totals as absent from the first progress frame on, and its
per-outcome counters correctly — which reads as a display bug rather than as
two shapes on one stream. There is one shape now.

`GET /api/v2/libraries` answers, for each library the account belongs to, its
`role` and `accepts_uploads`. The flag says whether the library takes files at
all. It is the operator’s decision, made with `waveflow library set-uploads`
and never through the API, and every member sees it: the role says who may
upload — `owner` or `manager` — and the flag says whether anyone can. A client
that reads it offers an upload only where the server would take one, instead
of hashing a whole file to be told `library_closed`.

`accepts_canvas`, on the same list, is the same kind of decision for canvases,
made with `waveflow library set-canvas`. It is a separate door: a library
closed to files may take loops, and the reverse.

`events_cursor`, on the same list, is the head of the library's
[change feed](#learning-that-a-catalogue-changed): the newest event's cursor,
or the watermark of what retention cut when nothing newer survives. A client
that has just read the catalogue starts following the feed from there. It
cannot learn that from the feed itself — asking from zero on a trimmed feed is
refused with `409`, and the refusal does not say where the cut is.

Setting a Subsonic credential is administrative, because it is what opens the
Subsonic facade to an account at all. Changing or switching off one that
already exists is not: see
[its own Subsonic password](#its-own-subsonic-password) below.

Setting a Subsonic credential returns a new API key exactly once:

```bash
curl -X PUT https://music.example.com/api/v2/admin/users/listener/subsonic-credential \
  -H "Authorization: Bearer ADMIN_ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"password":"a separate app password"}'
```

### API tokens

Long-lived tokens for scripts and integrations, as opposed to the session a
person signs into or the Authorization Code flow a native client uses. They
were a first-class table with scopes, expiry and revocation whose only entry
point was a shell on the host; issuing one is now a route.

```bash
curl -X POST https://music.example.com/api/v2/admin/users/scripts/tokens \
  -H "Authorization: Bearer ADMIN_ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name":"nightly backup","scopes":["catalog:read"]}'
```

The response carries the record and a `secret` beginning `wfapi_`. Only its
SHA-256 hash is stored, so the secret appears there and never again: the
listing returns names, scopes and timestamps, and a caller who loses a token
issues another rather than reading it back.

#### Its own clients

The routes above are administrative, and they are not the only way in. An
account lists, registers and revokes **its own** tokens at `/api/v2/api-tokens`
— a plain self-scoped resource like `/api/v2/bookmarks`, needing no
administrator:

```bash
curl https://music.example.com/api/v2/api-tokens \
  -H "Authorization: Bearer ACCESS_TOKEN"

curl -X POST https://music.example.com/api/v2/api-tokens \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name":"the kitchen speaker","scopes":[]}'

curl -X DELETE https://music.example.com/api/v2/api-tokens/TOKEN_UUID \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

This is safe because a token is never a promotion: the account's role is
checked apart from the credential's scopes, so a scope narrows and cannot
widen. An ordinary account issuing a token that names `admin` gets a token
that is still refused on every administrative route.

**A credential cannot mint one wider than itself.** An empty `scopes` list
means "everything this account has", so a token already restricted to
`write` asking for an empty list is refused with **403** — that would be an
escalation inside a single account. It may name scopes it holds, and only
those. An unrestricted caller — a signed-in session, or a token naming no
scope — may ask for anything.

A token belonging to another account answers **404** on the revoke, not 403:
naming it must not confirm that it exists.

**A credential minted this way expires.** `WAVEFLOW_API_TOKEN_TTL_SECS`, a year
by default and `0` for never. The reason is this route: before it, registering
a client needed the instance administrator, so a session taken for the fifteen
minutes of its access token could read a library and nothing more. Now it can
register a credential — and `expires_at` has been a column honoured by the
lookup since the table existed, and was never written.

**And never later than the credential that asked.** A token expiring tomorrow
minting one that expires in a year, and that one another, would make the
deadline decorative after a single hop. So a request arriving on an API token
gets the earlier of the policy and the caller's own expiry — the scope rule
applied to time, since a credential hands on no more than it holds in either
currency.

A **session a person opened** carries no such cap, deliberately: it is
short-lived and refreshes, and authorising something longer-lived than itself is
part of what it is for. Capping by it would make every client a person registers
die in fifteen minutes.

A session an expiring API token authorized through the native consent is not
one a person opened, and it **inherits the token's deadline**. Its access and
refresh tokens never outlive that deadline, however often it refreshes, so
`expires_in` may answer less than the usual lifetime as the deadline nears;
after it, the refresh is refused and the client must be authorized again. What
such a session authorizes or mints in turn carries the same deadline.

The administrative route is deliberately **not** bounded by that setting. An
operator provisioning a service account is a different act from a person
clicking a button in their settings: it carries an audit entry, it needs a role
no stolen session can reach, and a token that quietly stops working in a year is
an operational surprise an operator did not ask for. It is bounded by the
caller, though: a request arriving on an expiring credential gets a token that
expires with it, on this route as on the account's own, or an administrator
signed in with a token good until tomorrow could name their own account here and
walk out with one that never stops.

**Scopes are enforced on every route.** A token issued with a non-empty
`scopes` list is restricted to it, whatever the account behind it may do. Two
scopes are checked:

| Scope | Admits |
|---|---|
| `write` | any mutation: playlists, favorites, ratings, the queue, bookmarks, shares, scrobbles, scans |
| `admin` | the administrative routes, and everything `write` admits |

Reading needs no scope, so a token naming neither is read-only. That is a
statement about reading and not about `GET`: `GET /api/v2/uploads/{session_id}`
asks for `write`, because a transfer's state belongs to the flow that writes it,
and a `catalog:read` token is refused there. Every operation that can answer
`403` declares it in `openapi.json`, so a generated client has the branch
without having to know which reads are really writes. **Minting a
credential needs no scope either — it needs the absence of one**: the
authorization code flow at `POST /api/v2/oauth/authorize` is refused to any
token carrying a scope list at all, because the session it returns is
unrestricted and nothing on the grant records what asked for it. A narrowed
credential must not be able to mint a broader one. Pairing a device is done
from a session, which is what the flow is for. **A scope this
server does not know grants nothing**, which is why `catalog:read` reads and
does no more: there is no vocabulary to learn, only these two names to use.

A token issued **without** scopes is unrestricted and carries the account's full
authority. That is what the CLI has always produced, what tokens created before
this release hold, and what sessions and Authorization Code grants carry, so
nothing that works today stops working.

The check happens where the caller is resolved, not in each handler, so a route
cannot be added without choosing what it needs — the compiler asks. This
matters because the previous release stored scopes, returned them from the API
and printed them from the CLI while reading them nowhere.

**Minting a token for *another* account is administrative**, and these routes
are that: naming a username is the administrative act, and the answer is the
same from the CLI and from the API. An account mints, lists and revokes **its
own** through `/api/v2/api-tokens` and needs nobody — see
[its own clients](#its-own-clients) above for why that is safe and what bounds
it.

This paragraph used to say that an account could not mint one for itself at
all, on the reasoning that a token carries the authority of the account it
belongs to and so who may create one is a question about the instance. The
first half is true and the conclusion did not follow: a token carries that
authority and never more, because the role is checked apart from the scopes. So
the question is about the account, and the sentence was keeping a listener from
seeing which devices read their own library.

`DELETE` revokes one on either path; the token stops authenticating
immediately, and revoking it again answers `404`, because it is already not
working.

**Revoking a token ends what it authorized.** A device it paired through the
native consent, a token minted by a request arriving on it, and in turn
whatever those paired or minted, are revoked in the same transaction, and a
consent it gave that was not yet redeemed is spent. The token is the third
thing a credential hands on, after its scopes and its deadline: without it, a
token revoked because it leaked left behind the phone it had paired, still
refreshing. A session a person opened, and the tokens and devices it
registered, are not reached: they descend from the account, not from a token.
Deleting an account does the same for every token it held, so a token an
administrator minted for another account with one of their API tokens, or from
a session that descends from one, ends when the administrator's account is
deleted. One minted from a session the administrator opened with a password
descends from no token and stays, as every credential that session made does.
Credentials made before the lineage was recorded name no token and are not
reached either.

The `token create` CLI command remains, for bootstrapping an instance that
has no administrator session yet. Both paths go through the same service.

### Its own Subsonic password

The dedicated Subsonic password is the key to the facade, and it is typed into
third-party clients, on phones — the ordinary way an application password
leaks. Its owner can change it or switch it off:

| Route | Effect |
|---|---|
| `GET /api/v2/subsonic-credential` | whether this account holds one, and since when |
| `PUT /api/v2/subsonic-credential` | replaces the password **and** the API key |
| `DELETE /api/v2/subsonic-credential` | switches it off |

```bash
# null when the account holds none, rather than a 404
curl https://music.example.com/api/v2/subsonic-credential \
  -H "Authorization: Bearer ACCESS_TOKEN"

curl -X PUT https://music.example.com/api/v2/subsonic-credential \
  -H "Authorization: Bearer ACCESS_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"password":"a replacement of at least twelve characters"}'

curl -X DELETE https://music.example.com/api/v2/subsonic-credential \
  -H "Authorization: Bearer ACCESS_TOKEN"
```

```json
{ "created_at": 1757000000000, "updated_at": 1757900000000 }
```

**There is no `POST`, and that is the design rather than an omission.** An
account holding no credential cannot reach the facade at all, so creating one
does not narrow a door already open — it opens one. Whether every account may
open that door onto the server is the operator's decision, and these routes do
not take it. Rotating or switching off a credential that already exists takes
nothing from the operator: the door is open, and these change the key or shut
it. So `PUT` on an account holding none answers **404** and creates nothing.

**The API key moves with the password.** A leaked `wfsk_` key authenticates on
its own, so rotating one half would answer "my key has leaked" with a new
password and the same working key. The new key is returned once, like every
other secret here; only its hash is stored. Every Subsonic client of that
account stops working until the new password is entered in each of them —
which is the point, and worth saying in an interface before the button is
pressed.

**And the rotation is refused to a credential that could not hand on what it
returns**, with **403**. A `wfsk_` key carries neither scopes nor an expiry,
because the facade reads neither — so unlike an API token it cannot be narrowed
to match the credential that asked for it, and the only honest bound is on the
caller:

- a **scoped** caller is refused, since a token restricted to `write` would
  walk out holding an unrestricted key on the facade;
- an **expiring** caller is refused, since a token good until tomorrow would
  walk out holding a key that never stops. That is the same escalation in the
  other currency, and the one the self-minted token answers with
  `min(policy, caller)` — there is no `min` to take on a key carrying no
  deadline at all.

A signed-in session passes both, which is where the button lives.

**Switching it off is bounded by neither**, deliberately: it hands on no
authority, it takes some away. A narrowed or expiring credential closing a door
its own account holds is the one act always safe to allow, and refusing it
would leave a compromised account unable to act on the news with the credential
it has in hand. Switching off a credential that is not there answers **404**.

The Subsonic `changePassword` method is **not** this route and still requires
an administrator. It is part of the frozen v2.0-beta contract, and the native
surface is where a new rule belongs.

### A track's credits

`GET /api/v2/tracks/{track_id}` answers two lists of who is credited on a
track, and they are never merged.

`contributors` is the file's: what its tags say, each `{role, sub_role, artist}`
where `artist` is an artist of the library, `{id, name}`. Every `SongItem`
carries it.

`musicbrainz_credits` is what MusicBrainz says of the recording the track was
matched with (RFC-032), and only this route sends it:

```json
"musicbrainz_credits": [
  {"role": "composer", "name": "Kurt Cobain", "detail": null, "artist_mbid": "…"},
  {"role": "instrument", "name": "Dave Grohl", "detail": "drums (drum set)", "artist_mbid": "…"}
]
```

They are names. None is an artist of the library, so there is no `id` to
browse to; `artist_mbid` is the MusicBrainz artist, to link to and for nothing
else, and may be `null`. `role` is MusicBrainz's own name for the relationship:
`composer`, `lyricist`, `writer`, `arranger`, `producer`, `mix`, `engineer`,
`vocal`, `instrument`, `performer`, `orchestrator`, `conductor` or `remixer`
today, and a client shows one it does not know as it is. `detail` is the
instrument or the vocal part where the role has one. The list is in the order
MusicBrainz gives it, the writers of the song first, at most forty a track, and
empty for a track whose album was matched with nothing. A track `upsert` in the
library's feed announces a change of it. The Subsonic API does not carry them.

### Completing albums from MusicBrainz

With `WAVEFLOW_MUSICBRAINZ` on, the server compares the albums of the libraries
enrolled for it with MusicBrainz
([RFC-032](../rfcs/RFC-032-musicbrainz-library-enrichment.md)), and fills what
the files leave empty once a match is accepted: the genres of the tracks, the
year of the album and of the tracks, and the album's `original_release_date`.
It also gives each track the credits of the recording it was paired with, which
`GET /api/v2/tracks/{track_id}` answers as `musicbrainz_credits`
([below](#a-tracks-credits)). An album's `release` says on how many of its tracks
it credits somebody, as `credited_tracks`, as it was when the server last read
it for them: `null` when it has not since it keeps credits, which says nothing
either way. The album's own `credited` says whether a track of it that is there
carries a credit that release gave it. The two differ for an album applied
before credits were kept, until a pass has given them; and credits an earlier
release left on a track, which stay while `credits` is left out of the fields,
are not counted as this one's.
These routes are for a library's owner and managers; anyone else is answered
**404**, an administrator who is not one of them included.

| Route | What it does |
|---|---|
| `GET /api/v2/libraries/{library_id}/enrichment` | `available`, whether the operator allows it; `enabled`, whether the library is enrolled; the `fields` a match may fill; `auto_apply`, whether a sure match is applied without asking; whether a pass is `running`, and since when; whether one is `queued`, waiting for a scan to finish; `unreachable`, whether the last one found MusicBrainz down; and `albums`, the count in each state |
| `PATCH /api/v2/libraries/{library_id}/enrichment` | `{"enabled": true}` enrols the library and starts a pass; `false` takes it out, which is always allowed. Answers the status |
| `POST /api/v2/libraries/{library_id}/enrichment/run` | asks for a pass, **202**. One already running takes the request in |
| `GET /api/v2/libraries/{library_id}/enrichment/albums` | the albums compared, the most recent first: `state` narrows to one, with `offset` and `limit` |
| `POST …/enrichment/albums/{album_id}/accept` | `{"release_id": "…"}`, the `release.id` that was read: looks it up again and fills the album from it, whatever its score. Answers the album |
| `POST …/enrichment/albums/{album_id}/reject` | `{"release_id": "…"}`, the one that was read: refuses it, and takes back what an earlier match still fills. No pass looks at the album again unless it is retried. Answers the album |
| `POST …/enrichment/albums/{album_id}/undo` | `{"release_id": "…"}`, the one that was read: empties what a match filled, and refuses the album as `reject` does. Answers the album, one whose files are all away included |
| `POST …/enrichment/albums/{album_id}/retry` | forgets the decision, undoing it first, and asks for a pass to look again, **202** |
| `POST …/enrichment/albums/accept-confident` | `{"as_of": …}`, the status's `albums.confident_as_of`: accepts every `confident` album decided no later than that, **202** with the status. The date is the decision's, not the album's: one whose tracks changed since, and which no pass has compared again, is among them, and is compared as it then is; one none of whose files is there is not. With no `confident` album the status says `null`, and there is nothing to accept. The pass applies them one after another, looking each up again: `albums.accepting` says how many are left |

Enrolling while the operator's switch is off, and asking for a pass, accepting or
retrying while either is, answer **409** `enrichment_off`; refusing and undoing
work with both off, since they ask nothing of MusicBrainz. The other refusals,
each a **409** that wrote nothing, are `enrichment_not_waiting` when the album
has no match the act applies to, `enrichment_moved` when it changed while
MusicBrainz was being asked or is about another release than the one named,
and `enrichment_unfit` when the release is gone from
MusicBrainz or has none of the album's tracks any more. Accepting answers **503**
when MusicBrainz does not. Turning the library's switch off forgets the albums
accepted together whose turn had not come.

**Artists are compared too, and never applied on their own**: two bands are
called Nirvana, and nothing in a name says which one a library holds. Once the
albums are done a pass asks about each artist a track that is there names, and
what it finds waits as `pending` until an owner or a manager accepts it. The
candidate comes from the best evidence there is: the identifier the files carry
(`named_by_files`), else the artist a matched album credits alone under this
very name, else a search by name. `album_evidence` counts the albums that vouch
for it that way, zero for a candidate a search found alone; `score` is the
search's own, lowered when several artists share the name. The status counts
them under `artists`: `total`, `undecided`, `pending`, `accepted`, `rejected`,
`no_match`, and `credited`, those of the pending ones that accepting together
takes, with `credited_token`, which names those very artists (`null` with
none).

| Route | What it does |
|---|---|
| `GET /api/v2/libraries/{library_id}/enrichment/artists` | the artists compared, the most recent first: `state` narrows to one of `pending`, `accepted`, `rejected` and `no_match`, with `offset` and `limit`. Each has its `candidate`, the MusicBrainz artist with its `disambiguation`, `kind`, `country`, `area`, `begin_date`, `end_date` and `genres`; `null` when nothing was found |
| `POST …/enrichment/artists/{artist_id}/accept` | `{"musicbrainz_id": "…"}`, the `candidate.id` that was read: reads the artist's record again and accepts it. One refused before can be accepted after all |
| `POST …/enrichment/artists/{artist_id}/reject` | `{"musicbrainz_id": "…"}`, the one that was read: refuses it, and no pass proposes it again |
| `POST …/enrichment/artists/{artist_id}/undo` | `{"musicbrainz_id": "…"}`, the one it was accepted as: takes the acceptance back, and refuses the artist |
| `POST …/enrichment/artists/{artist_id}/retry` | forgets the decision and asks for a pass to look again, **202**. The body is the row that was read, `{"state": …, "musicbrainz_id": …, "updated_at": …}` with `musicbrainz_id` the `candidate.id` or `null`: an artist decided of since answers `enrichment_moved` and keeps its decision, so that an acceptance made meanwhile is not taken back unseen, be it within the millisecond |
| `POST …/enrichment/artists/accept-credited` | accepts every pending artist a matched album vouches for and whose record a pass read, asking nothing of MusicBrainz; answers the status after. The body is `{"token": …}`, the status's `artists.credited_token`: it names the artists that were counted, and if they are no longer those, by one more, one less or another candidate, nothing is accepted and the answer is `enrichment_moved`. Read the status again and confirm on its count. With `credited` at zero the token is `null` and there is nothing to send: do not call the route. An artist none of whose tracks is there any longer is left out, as it is of the list and of the counts; so is one whose files have changed identifier since it was compared, which accepting it alone answers `enrichment_moved` for, until it is retried |

The refusals are the albums': `enrichment_off`, `enrichment_not_waiting`,
`enrichment_moved` when the artist waits with another candidate than the one
named, and `enrichment_unfit` when MusicBrainz no longer has that artist.
Accepting one, accepting together and retrying need both switches on; refusing
and undoing do not. An accepted artist's facts are answered with its page, as
`enrichment.musicbrainz` on `GET /api/v2/artists/{artist_id}`, to every member
who can read the artist: the same object as `candidate`, `null` until someone
accepts one, and there whether or not a metadata provider is configured. The
artist is announced as an `upsert` on the library's feed when they come and go.

**A fill never replaces a value.** What shows is the correction, else the file's
tag, else the fill. A tag that appears later takes the field, a correction that
is removed gives the fill back, and undoing leaves both alone: it empties only
what still shows the fill. The tracks and the album that changed are announced as
`upsert` events on the library's feed, with no origin device.

An album's `state` is `confident` when the evidence leaves no doubt, `pending`
when the release is plausible and for someone to judge, and `no_match`, with no
`release`, when nothing was worth proposing. It is `applied` once its release was
accepted, by someone or by the server, and `rejected` once that was refused or
undone; `decided_at` says when. `filled` says a match has given something to the
album, so that it can be undone, whatever its state: an album that stops fitting
its release waits again with what it was given. `score` goes from 0 to 1;
`paired_tracks` of the album's `track_count` are matched with one of the
`release`'s `track_count`. `named_by_files` says the files carry the release's
identifier: it was then looked up rather than searched for, and is confident as
soon as every track pairs. `pending_reason` says why an album that could have been
sure waits: `no_longer_confident` when it was confident or applied and changed,
`dated_earlier` when its files date it from before the record came out, which is
often another record of the same title. `outdated` says the
album changed after it was compared, at `compared_at`: until a pass compares it
again, `state`, `pending_reason`, `score`, `named_by_files` and `release` are
about the album as it was, beside a title and a `track_count` that are today's.

In `release`, `date` is when that edition came out and `original_release_date`
when the record first did, which is the date a match fills, or the
edition's again when MusicBrainz does not know the first; `genres` are the
three at most it fills. Its page is
`https://musicbrainz.org/release/{id}`.

### External workers

A worker is a program an operator runs beside the server — one that acquires
records, say, or finds music videos ([RFC-033](../rfcs/RFC-033-external-workers.md)).
It only ever calls the server, and it is not an account: an administrator
registers it and hands it a token of its own.

| Route | Effect |
|---|---|
| `GET /api/v2/admin/workers` | `enabled` (`WAVEFLOW_WORKERS`), the protocol versions and capabilities this server knows, and every registered worker |
| `POST /api/v2/admin/workers` | registers one: `name` (up to 64 characters, unique whatever its case), `description`, `max_jobs` (1 to 64, 4 when absent); **201** with its `secret`, once |
| `PATCH /api/v2/admin/workers/{worker_id}` | changes `name`, `description`, `max_jobs`, or `disabled`, which stops its token at once |
| `POST /api/v2/admin/workers/{worker_id}/token` | a new `secret`, once; the old one stops working at once |
| `DELETE /api/v2/admin/workers/{worker_id}` | deletes it; its token stops working at once |

Administrators only. Handing out a token — registering, a new token — and
putting one back in service — `PATCH` with `"disabled": false` — need a
session a person opened: an API token, or a session an API token authorized,
answers **403** `interactive_session_required`, and with passwords off a
session the provider did not open answers `provider_sign_in_required`. An
administrator's API token may still list, rename, disable and delete workers.
Each change asks again, as it is written, whether its author is still an
administrator (**403** if not) and whether the session it came on is still
live (**401** if not). A name already taken answers **409**. Every change is
in the audit trail.

The token starts with `wfw_`, and that prefix is the boundary: a worker token
opens the routes under `/api/v2/worker/` and nothing else, and no other
credential opens them. Each is refused by its shape before it is looked up.

A worker's first call is `POST /api/v2/worker/hello`:

```json
{
  "protocols": ["1-draft"],
  "software": {"name": "my-worker", "version": "0.1.0"},
  "capabilities": ["job:acquire.release", "library:deliver"]
}
```

The answer names the version agreed on — the first the worker offered that the
server speaks, or `null` when there is none — every version the server speaks,
the declared capabilities it `recognised` and those it does not (`unknown`,
ignored rather than refused, so a newer worker runs against an older server),
`max_jobs`, and `libraries`: what is in force, library by library — what each
library grants the worker that it has just declared. Protocols and capabilities are spelled in lower-case ASCII,
digits and `:._-`; at most 8 protocols and 64 capabilities. The server records
the software, the recognised capabilities and the time, which the registry
shows as `last_seen_at`.

`1-draft` may still change between releases, until the conformance suite
settles version 1. Registering grants nothing: what a worker may do in a
library is granted by that library's owner or a manager, below; what it may do
in an account waits for the `accounts` extension. With `WAVEFLOW_WORKERS` off,
the routes under `/api/v2/worker/` answer **404**; the others stay, so a
library can be prepared before workers are let in.

#### Grants and policies

A library's owner or a manager decides what each worker may do there, and what
a new job of each kind needs. Anyone else — a listener, an administrator who
is not a member, a stranger — is answered **404**, as for a library they
cannot see.

| Route | Effect |
|---|---|
| `GET /api/v2/libraries/{library_id}/workers` | every registered worker, with what it `declared` in its last `hello`, what this library `granted` it, and what is `in_force`: both, the worker enabled |
| `GET /api/v2/libraries/{library_id}/workers/{worker_id}` | one of them |
| `PUT /api/v2/libraries/{library_id}/workers/{worker_id}` | `capabilities`: `catalog:read`, `audio:read`, `library:deliver`, `request:create`, `job:<kind>`; an empty list withdraws the grant. Optional `expected`: the `granted` the caller read, or **412** and nothing written |
| `GET /api/v2/libraries/{library_id}/job-policies` | the policy of each kind this release offers |
| `PUT /api/v2/libraries/{library_id}/job-policies` | `policies`: `[{"kind": "acquire.release", "policy": "manual"}]`; a kind left out keeps its own |

A capability is in force only when the worker declared it in its last `hello`
under its current token, the library grants it, and the worker is enabled;
every call a worker makes checks all three again. Narrowing or withdrawing a
grant ends at once the attempts the worker holds there on what it no longer
covers. The grant is replaced whole: a client that changes one capability
sends the others back as it read them, and would hand back one that another
manager took away in between. So it sends what it read as `expected`, the
worker's `granted`, compared as a set with the grant as it stands in the
transaction that writes: when the two differ the answer is **412**
(`worker_grant_moved`), nothing is written, and the client reads the worker
again and makes its change on that. A body without `expected` replaces the grant
whatever it was. A policy is `off`, where nobody can ask for the kind, `manual`,
where the owner or a manager approves each job, or `auto`, where the library
approves on its own; every kind starts `off`. Under `auto`, a job whose
request named its edition is queued as soon as the server has read that
edition from MusicBrainz and frozen its tracklist, exactly as an approval
would, with no account named as its decider; a job naming only a release
group waits for the owner or a manager to choose the edition, as under
`manual`. This happens in the background, so the request is answered
`pending` first; while MusicBrainz cannot be reached the job stays `pending`
and is tried again every fifteen seconds. An edition MusicBrainz does not know,
or files under another release group, can never be fetched for that request:
the server refuses the job, with `error_code` `edition_unknown` or
`edition_not_in_group`. Turning a kind to `auto` approves, the same way, the
jobs already waiting that name their edition. This release offers one kind,
`acquire.release`. Grants and policy changes are in the audit trail.

#### Looking a record up

A record is asked for by its MusicBrainz release group, and approved with one
edition of it. Both are looked up through the server, which asks MusicBrainz
with its own client: the answer is the same whichever worker will fetch the
record, and no worker is asked anything.

| Route | Effect |
|---|---|
| `GET /api/v2/catalog-search/releases` | `q`, a title of up to 200 characters; optionally `artist`, `release_group` to keep the editions of one group, and `limit` from 1 to 25. Answers `releases` in MusicBrainz's order: `release_mbid`, `title`, `artist`, `date`, `country`, `status`, `track_count`, and its `release_group` (`release_group_mbid`, `title`, `primary_type`, `secondary_types`, `first_release_date`) |
| `GET /api/v2/catalog-search/releases/{release_mbid}` | one edition, the same fields and its `tracks` as an approval would freeze them: `track_mbid`, `recording_mbid`, `disc`, `position`, `title`, `length_ms` |

The search is open to a member of a library where releases can be asked for,
and to an owner or a manager of any library, who may have an edition to
choose; anybody else is answered **404** and nothing is sent. MusicBrainz
allows one request every 1.1 seconds for the whole server, shared with
approvals, so one search runs at a time for an account and a second waits
for the first. A search goes to its end once it has started, even if the
request that asked is closed, and holds the account's turn until then:
closing a request does not make room for another. Search when the person
has finished typing, not on every key. **503** `musicbrainz_unavailable`
when MusicBrainz is off, cannot be reached, or has not answered within
twenty seconds; **422** for an edition an approval would refuse, its
tracklist empty or out of bounds, or filed under no release group. A search
lists at most 25 releases, and a group with more editions than that does not
show them all: an approval takes any `release_mbid` of the group, listed or
not. There are no covers yet.

#### Requests and jobs

A member asks for a record; the server keeps the request and the job apart, so
two members asking for one record make two requests on one job.

| Route | Effect |
|---|---|
| `GET /api/v2/capabilities` | what the caller may ask for: `libraries`, each `library_id` they belong to with its `job_kinds`, a `kind` and whether a worker that could take it is online (`worker_online`) |
| `POST /api/v2/requests` | `library_id`, `kind`, `release_group_mbid`, optionally `release_mbid`, a `title` and an `artist` to show, a `note`; **201** with the request and its job |
| `GET /api/v2/requests` | the caller's `requests` in the libraries they belong to, the newest first, each with its job's `state`, edition, phase and error; `limit` and `cursor` page them |
| `DELETE /api/v2/requests/{request_id}` | withdraws it; **204** |
| `GET /api/v2/libraries/{library_id}/jobs` | the library's `jobs`, the newest first, each with its standing `requests` and a count of `withdrawn_requests`; `?state=pending` keeps one state; `limit` and `cursor` page them |
| `GET /api/v2/libraries/{library_id}/jobs/{job_id}` | one job and its trail of `events` |
| `POST /api/v2/libraries/{library_id}/jobs/{job_id}/approve` | queues a `pending` job with its edition, which the server reads from MusicBrainz |
| `POST /api/v2/libraries/{library_id}/jobs/{job_id}/refuse` | ends a job no worker holds yet |
| `POST /api/v2/libraries/{library_id}/jobs/{job_id}/cancel` | ends a job, even one a worker holds, until it is `publishing` |
| `POST /api/v2/libraries/{library_id}/jobs/{job_id}/publication/retry` | publishes again a blocked publication (see [Publishing](#publishing)) |
| `POST /api/v2/libraries/{library_id}/jobs/{job_id}/publication/abandon` | abandons a blocked publication; the job ends `failed` |

A client reads `GET /api/v2/capabilities` before it offers to ask for
anything. A kind is listed for a library when its policy there is not `off`
and a worker could take it and deliver: one the library grants `job:<kind>`
and `library:deliver`, enabled, that declared both under its current token,
in a library that accepts uploads. It is the rule a claim holds to, so a kind
is listed exactly where a job of it would be handed to some worker. A request
can be made without that, since the policy alone opens it, but it would wait
for a worker that could deliver it. `worker_online` says whether one of those workers called the
server in the last five minutes: a request made while none did waits until one
comes back, and a client says so rather than let it wait unexplained. The
server keeps that in memory, so after a restart every worker reads as offline
until its next call, which a waiting worker makes within thirty seconds. A
library that offers nothing is listed with no kind, and with
`WAVEFLOW_WORKERS` off every library is.

Both lists come a page at a time: `limit` from 1 to 200, 100 when absent, and
the answer's `next_cursor` passed back as `cursor` for the next page, `null`
on the last. A cursor the server did not hand out answers **422**.

A client that reads one of a library's jobs several times a moment apart,
from the list, from one state of it, from the job itself or from the answer
to a decision, tells the later reading by the job's `updated_at`: every
statement that writes a job moves it forward, never back and never by
nothing. Who asked can change without the job being written, when a request
joins it, or is withdrawn while another stands. Of two readings with the same
`updated_at`, the later one has more requests ever made (the standing ones
and `withdrawn_requests` together), or as many and more withdrawn. Two
things neither tells. The worker a job names, renamed or deleted, changes in
the next reading and dates nothing. And a job's trail of `events` can grow
with nothing else of the job changing, as when a merge brings a job requests
from members who had already asked it: the trail is read from the job itself.

A request names a release group, and an edition when the member chose one. One
naming the edition joins the live job for it, provided that job is for the
same group (**422** otherwise); one that does not joins the live job for an
edition of that group only if exactly one names an edition, and otherwise
waits on its own `pending` job until the edition is chosen. Whether an
edition belongs to the group is checked at approval, against MusicBrainz. A
member has at
most 20 live requests in a library (**429** `request_limit_reached`), cannot
ask twice for what they already asked (**409** `conflict`), and cannot ask for
a kind the library has `off` (**409** `job_kind_off`). A member withdraws
their request, never the job; a job left with no request before any worker
first claimed it is cancelled, and one claimed once runs on for the library
even when its attempt was given back. A member who leaves the library no
longer sees or withdraws the requests they made there (**404**). An account
deleted takes its requests with it, and a job they alone kept alive, before
any worker first claimed it, is cancelled as a withdrawal would have
cancelled it.

Approving a release job names its edition by its MusicBrainz identifier, or
names nothing when the request already did:

```json
{"release_mbid": "…"}
```

The server reads that release from MusicBrainz and freezes it into the job's
`payload`: the release group, and the edition's title, artist and tracklist,
each track with its `track_mbid` (the MusicBrainz track, unique on the
edition, which a delivery will name), its `recording_mbid`, `disc`,
`position`, `title` and `length_ms`. The worker fetches that edition and no
other. An edition MusicBrainz files under another release group than the
request's answers **422** `edition_not_in_group`; one it does not know, one of
more than 500 tracks or with a place taken twice, and an approval naming no
edition for a request that named none, answer **422**; a job asked for by
edition takes that edition only (**422** otherwise, before anything is sent).
When MusicBrainz cannot be reached, or has not answered within its budget —
the longest request `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS` allows and
half a minute more, which this route's timeout makes room for — the approval
answers **503** `musicbrainz_unavailable` and the job stays `pending`:
approve again later.
Titles longer than 300 characters are cut, the edition's title and artist at
200. Any other field in the body is refused (**422**), the edition as earlier
releases took it included. A job that named
no edition, approved with one another live job already fetches, joins it: its
standing requests move to that job, which keeps its state and attempts (and is
queued with this edition if it was still pending), and the approval answers
**200** with that job. The approved job ends `merged`, its `merged_into`
naming the other; a member already standing on both keeps one request. The
two must be under the same release group (**409** otherwise). A job is
`pending`, `queued`, `claimed`, then ends `succeeded`, `not_found`, `failed`,
`refused`, `cancelled`, `expired` or `merged`; a claimed job is `delivering`
from its first receiving session, and `publishing` once its worker's manifest
is accepted, until the server has published it.
Every decision is in the audit trail, and every transition in the job's own.

#### Claim, heartbeat, report

| Route | Effect |
|---|---|
| `POST /api/v2/worker/jobs/claim` | `kinds`, `count` (1 to 16, 1 when absent), `wait_seconds` (up to 30, 30 when absent); `jobs`, oldest first |
| `POST /api/v2/worker/jobs/{job_id}/heartbeat` | `attempt_id`, `phase` (`searching`, `downloading`, `converting`, `delivering`), `done` and `total`; the new `lease_expires_at` |
| `POST /api/v2/worker/jobs/{job_id}/report` | `attempt_id`, `outcome` (`succeeded`, `not_found`, `failed`), `error_code`, `detail`, and with `succeeded` its `manifest` |

A claim hands over queued jobs of the kinds named that the worker declared and
a library grants it, never more than `max_jobs` leaves room for: a worker
already holding that many is answered an empty list at once. A kind that ends
in a delivery, as `acquire.release` does, asks for the delivery too: the
worker declares `library:deliver`, the library grants it that beside the
kind, and the library accepts uploads. Short of any of the three the job is
not handed over: it stays queued, uncounted, for a worker that could deliver
it, and the claim is answered as if it were not there. Nothing in the answer
says which is missing; `hello` lists what is in force library by library,
and a library where it names `job:acquire.release` without
`library:deliver` is one whose releases this worker will not be handed. With
nothing to
hand over, the claim waits up to `wait_seconds` for a job to be queued; the
claim is not cut short by `WAVEFLOW_REQUEST_TIMEOUT_SECS`, which it is given
on top of its longest wait. A
worker that has not said `hello` under its current token is answered **409**
`worker_hello_required`. Each job carries its `attempt_id`, its `payload` — for
`acquire.release`, the frozen edition under `release` — its `attempt` number,
`lease_expires_at`, `attempt_deadline` and `heartbeat_interval_ms`.

Heartbeat every `heartbeat_interval_ms`, half the two-minute lease; only a
change of phase reaches the job's trail. **409** `worker_attempt_ended` means
the attempt no longer holds the job — its lease ran out, a grant was narrowed
or withdrawn, the kind is no longer declared, its own report ended it — so
drop it; **410**
`worker_job_stopped` means the job was cancelled, or failed past its limit,
so stop. A worker disabled, deleted or given a new token hears **401** on
every call, before any attempt is looked at: its attempts were already
released, so it stops them all, and works again only once an administrator
enables it or hands it the new token. Whichever deadline comes first decides:
a lease that lapsed before the six-hour limit requeues the job, one still held
at the limit fails it. On boot the server renews every lease in progress
before taking a call; should that fail, heartbeats and reports answer **503**,
touching nothing, until a retry succeeds, so call again. A lease that runs out puts the job back in the queue, and after its
third attempt the job ends `expired`; an attempt released because of the
worker's grant or registration does not count, unless its lease had already
run out (it counts) or its limit had passed (the job fails `timed_out`). An attempt running six hours
ends the job `failed` with `timed_out`.

A report ends the attempt. `failed` needs an `error_code` — `unavailable`,
`quality_unavailable`, `rejected_content`, `timed_out` or `internal` — and
`not_found` may carry one; `detail` is free text of up to 1,000 characters,
shown to the people reviewing the job. The same report repeated answers what
the first did, as long as the capability is still in force (**409**
`worker_attempt_ended` once it is not); a different one for the same attempt
answers **409** `conflict`. `succeeded` carries the manifest of the files the
attempt delivered, and is answered `publishing`: see [Publishing](#publishing).

#### Delivering files

| Route | Effect |
|---|---|
| `POST /api/v2/worker/jobs/{job_id}/uploads` | `attempt_id` and `offers`, each a `full_hash` (BLAKE3, hex), `size_bytes` and `extension`; a `verdict` per offer |
| `GET /api/v2/worker/uploads/{session_id}` | the session's `next_chunk`, `received_bytes`, `chunk_bytes`, `staged` and `expires_at` |
| `PUT /api/v2/worker/uploads/{session_id}/chunks/{index}` | one fragment, `application/octet-stream`, exactly `chunk_bytes` long but for the last |
| `POST /api/v2/worker/uploads/{session_id}/commit` | ends the file: its `session_id`, `full_hash` and `size_bytes` once staged |

A worker hands a file over as a member does
([RFC-008](../rfcs/RFC-008-receiving-a-file.md)), through sessions bound to its attempt.
Every call checks again that the worker is enabled under its current token,
that the attempt holds the job (**409** `worker_attempt_ended`, **410**
`worker_job_stopped`), that the library grants it `library:deliver` (**403**
`worker_delivery_not_granted`) and the job's kind, and that the library
accepts uploads (**409** `library_closed`). A session answers the worker that
opened it and no other: anyone else's, and one that is gone, answer **404**
alike.

Each offer is answered `accepted` with its session, `staged` (this attempt
already staged these bytes) with its session, `present` with the `track_id`
the library already holds them as, `unsupported_format`, `too_large`,
`too_many_sessions` (one session per track of the edition), `ceiling_exceeded`
or `quota_exceeded`. A job's files share one ceiling, ten gibibytes for a
release, counting what the attempt staged and the sessions it has open; the
library's upload quota counts every member's session and every worker's. An
offer batch takes as many offers as a member's negotiation,
`WAVEFLOW_UPLOAD_BATCH_LIMIT`. The attempt's first session moves the job to
`delivering`.

A commit recomputes the hash and reads the file as a scan would; a file that
is not the bytes announced, or not one the catalogue can read, answers
**422** and its session is closed and its file deleted: offer the file again
to start over. A disk that cannot be read, while hashing or while reading the
tags, answers **503** and keeps the session: commit again. A staged file
stays where no scan looks, visible nowhere, until the job publishes it; a
commit repeated answers the same. When the attempt ends, by its report or
otherwise, its sessions end with it, and their files are deleted. So do they
when the library withdraws `library:deliver` alone: the sessions are closed
for good at once, though the attempt runs on and, granted again, starts its
files over in new sessions. A library's path cannot change while
a worker's files wait in it (**409** `conflict` on its `PATCH`), and a
library deleted takes them with it.

#### Publishing

A worker that delivered reports `succeeded` with a `manifest`: each file it
delivered, and the track of the frozen edition it is.

```json
{
  "attempt_id": "…",
  "outcome": "succeeded",
  "manifest": [
    {"track_mbid": "…", "session_id": "…"},
    {"track_mbid": "…", "track_id": "…"}
  ]
}
```

A file the attempt staged is named by its `session_id`; one an offer answered
`present` is named by the library's `track_id`, which the job then records.
The manifest names at least one file, each a track of the edition's tracklist
by its `track_mbid`, no track twice and no file twice; a session must be this
attempt's, still open and staged, and a track available in the library. A
manifest that does not hold, and `succeeded` without one, answer **422** and
change nothing: the attempt still holds its job. A manifest on `not_found` or
`failed` is refused the same way. The report body may be up to 128 KiB.

Accepting the manifest is the point of decision. One transaction re-checks
everything a delivery call checks — the worker, its attempt and lease, the
grants, the library accepting uploads — so a revocation that came first is
answered as on any delivery call (**403** `worker_delivery_not_granted`,
**409**, **410**) and the attempt's files are deleted. Otherwise the manifest
is recorded, the final path of every file is reserved, and the job moves to
`publishing`; the report answers `{"job_id": "…", "state": "publishing"}`.
From then the files are the library's: a heartbeat answers **409**
`worker_attempt_ended`, the lease and the six-hour limit no longer apply, a
grant withdrawn or a worker disabled takes nothing back, the job can no longer
be cancelled (**409** `conflict`), and the server publishes exactly that
manifest. Files the attempt staged and left out of the manifest are deleted.
The same report repeated still answers `publishing`; a different one answers
**409** `conflict`.

The server then moves every file to its final path, named by its hash as a
member's upload is, and creates the tracks, their library events and the job's
record of them in one transaction that also marks the job `succeeded`. Nothing
of the job is visible before that transaction: a scan meeting a file already
moved writes no track for it. A final path that already holds the same bytes —
the same file uploaded by a member in the meantime — is reused and no second
track appears. A server stopped in the middle publishes the job when it boots
again, and its tracks appear once.

A final path that holds other bytes, a file that cannot be moved or read, or
one that is no longer the bytes the manifest accepted (a staged file replaced,
a held track whose file changed or went, read on the disk itself and not from
what the last scan saw), stops the publication. So does a failure of the
server's own while it writes the tracks: that job stops and no other. There,
a cause that may pass, a lock or a full disk as the database reports them, is
tried again a few times first. A disk that refuses a file while it is moved or
read is not: the job says `disk_error` at once, and making room does not set
it going again.
The job stays `publishing`, with `publication_blocked` saying why —
`final_path_taken`, `file_missing`, `unreadable`, `file_changed`, `disk_error`
or `server_error` — and `publication_blocked_at`; nothing of it is
visible and nothing that was there before is overwritten or deleted. It is
tried again at every boot, and one whose failure the server could not write
down is tried again at its next pass: until then it shows an earlier reason,
or none. The owner or a manager can **retry** it once the
cause is gone, which publishes the whole manifest in the background, or
**abandon** it: the files the publication moved are deleted while they still
hold the delivered bytes and nothing else counts on them (a track of the
library, another publication of the same bytes, a member's upload of them),
its staged files go with them, and the job ends
`failed` with `error_code` `publication_abandoned` and the reason in
`error_detail`. A file that will not go, or that changed while the server
read it, answers **503** and leaves the job blocked: abandon again. The
server reads every file it moved before deleting it, so abandoning a large
delivery can outlast the request: it answers **408** and goes on to its end.
Read the job then: `failed` once it is done, still blocked if a file would
not go, in which case abandon again. Abandoning again while it runs answers
**409**. Both answer **409** `conflict` for a job that is not
blocked, and both are in the audit trail.

A job, and every request on it, says what the manifest delivered under
`delivery`: `delivered` and `total` tracks of the edition — a manifest naming
fewer is a success that says "4 of 12" — the `missing` tracks of the edition
in its order, and the `files` delivered, each with its `track_mbid` and the
library's `track_id` once the publication made it. `delivery` is `null`
before a manifest is accepted.

## Errors and retry rules

Native JSON errors use:

```json
{"code":"validation_error","message":"The request is invalid"}
```

| HTTP | Code | Client action |
|---:|---|---|
| 400 | `ingress_path_invalid` | Only on Home Assistant's ingress listener (RFC-030): the request did not name its prefix in `X-Ingress-Path`. Home Assistant always does; nothing else should reach that listener. |
| 401 | `unauthorized` | Authenticate again; never infer whether an account exists. |
| 403 | `forbidden` | Stop or request the required role/origin. |
| 403 | `origin_rejected` | The browser is not on the server's address: open it at `WAVEFLOW_PUBLIC_URL`, or correct that setting. |
| 404 | `not_found` | Treat the resource as missing or inaccessible. A path under `/api/` that no route handles answers this code too. |
| 404 | `track_not_found` | `POST /api/v2/scrobbles`, `GET /api/v2/tracks/{track_id}` and `GET /api/v2/tracks/{track_id}/lyrics`: the account can see no such track. A queued listen may be dropped on it; on any other `404`, keep the listen. |
| 409 | `conflict` | The operation ID was reused for another intent; reconcile and use a new ID only for a genuinely new operation. |
| 409 | `cursor_expired` | Discard the sync projection and take a fresh snapshot. |
| 409 | `worker_attempt_ended` | A worker's attempt no longer holds its job: drop the job, and claim again. |
| 409 | `worker_hello_required` | Say `hello` under the current worker token before claiming. |
| 409 | `job_kind_off` | The library does not take requests of this kind; nothing to retry. |
| 409 | `enrichment_off` | Completing albums from MusicBrainz is off, for the server or for this library: nothing was asked. Read the status to see which. |
| 409 | `enrichment_not_waiting` | The album has no match to accept, to refuse or to undo. Read it again. |
| 409 | `enrichment_moved` | The album, its match or its library changed while MusicBrainz was being asked. Nothing was written. |
| 409 | `enrichment_unfit` | MusicBrainz no longer has the release, or none of the album's tracks is on it. Nothing was written; `retry` looks for another. |
| 412 | `queue_revision_moved` | `PUT /api/v2/queue` named a revision the queue has moved past: nothing was written. Read the queue again and decide what to write. |
| 412 | `worker_grant_moved` | `PUT /api/v2/libraries/{library_id}/workers/{worker_id}` named a grant that is no longer the library's: nothing was written. Read the worker again and make the change on what it is granted now. |
| 410 | `worker_job_stopped` | The job was cancelled or failed past its limit while the attempt ran: stop working on it. |
| 429 | `request_limit_reached` | The member has as many live requests in the library as one may; wait for some to end. |
| 409 | `share_address_missing` | Only inside Home Assistant, on a server with no `WAVEFLOW_PUBLIC_URL` (RFC-030): no share was made, since its link would have no address anyone outside the panel could open. Set the public URL, or create the share from the server's own address. |
| 422 | `validation_error` | Correct the request; retrying it unchanged cannot succeed. |
| 422 | `library_not_writable` | The server cannot write in the library's folder, so it was not opened to uploads, or not moved while open. Nothing was saved; the folder is the operator's to fix. |
| 429 | media response | Back off and honour `Retry-After`; a transcode concurrency limit was reached. |
| 503 | `service_unavailable` | Retry with bounded exponential backoff. |

Never branch on status `409` alone: its codes require different recovery
paths, and `conflict` and `cursor_expired` opposite ones.

## Endpoint inventory

The tables above describe common workflows. The authoritative route and schema
inventory is always the running server's `/reference` or `/openapi.json`; use
that contract when generating a client.
