# Changelog

Notable changes to WaveFlow Server. Dates are the release date; the version is
the one `Cargo.toml` carries and the tag `release.yml` refuses to publish if the
two disagree.

The desktop app at [`InstaZDLL/WaveFlow`](https://github.com/InstaZDLL/WaveFlow)
consumes `/api/v2`, so anything that changes the shape of a response is called
out first, whether or not it breaks a compile.

## [Unreleased]

**`POST /api/v2/playlists` and `PATCH /api/v2/playlists/{playlist_id}` take as
many tracks as a playlist may hold**, 10,000. Both were under the server-wide
body ceiling of 16 KiB, so a request naming more than about four hundred
tracks was answered `413` before its length was judged. Four routes are new:
`GET /api/v2/artists/{artist_id}/songs`, and `membership`, `add-missing` and
`remove-tracks` under `/api/v2/playlists`. No response changes shape, and the
database schema is 2.6.0's. On the Subsonic API, `getBookmarks` alone moves: it
leaves out an episode heard to its end.

### Added

- **"Add to a playlist"** in the menu of every track, on an album, on an
  artist, and on their tiles, by a button or a right click. The window stays
  open, says which playlists hold the tracks already, adds none twice, and a
  second press takes the addition back.
- **An artist plays and queues as an album does**, from their page or their
  tile's menu: every track, record by record.
- **A playlist's rows have a grip** to drag them by. A finger drags by it too,
  where only the arrows moved a row before.
- **A playlist can be renamed**, from its menu, on its page or on its tile.
- **An episode says how far it was heard**: "Finished", or the time left and a
  bar, which moves while it plays. Kept for each account, on every device. An
  episode finished before this version reads as not begun, since nothing was
  kept of it, and so does one whose feed gives no length. An episode
  bookmarked at exactly its length is a finished one: `getBookmarks` leaves it
  out.

### Changed

- **The web player is redesigned** ([the
  plan](docs/plans/web-client-redesign-plan.md)): new colours for the two
  default themes, a display face for the titles, redrawn icons and one
  stylesheet in place of three. The fourteen themes and the nine languages
  stay. Playfair Display leaves the bundle, Manrope enters it.
- **`/` is a home page, and the albums are at `/albums`.** A mix or a playlist
  to start, what was played last, the albums added last and the account's
  playlists. Every other address is what it was.
- **Explore** (`/explore`) gathers genres, folders, random, recently played,
  statistics, now playing, radio, podcasts and offline, which leave the rail.
  The rail lists the account's playlists instead, eight at most.
- **Manage is an area of its own**, with its rail and an overview: a library's
  upkeep for its owners and managers, uploads, and the server's pages for an
  administrator. Settings › Administration becomes five pages there,
  Libraries, Accounts, Activity, Updates and Workers; `/settings/admin` opens
  the first. Playback goes on between the two.
- **On a computer, a top bar** carries back and forward, the search, a press
  that flips light and dark, and the account with its sign-out. `Ctrl K` or
  `⌘ K` reaches the search, whose address follows what is typed.
- **The player opens out as a sheet** from the names in its bar, with every
  control of it, over the page or on a phone.
- **A song row ends in a heart and one menu.** "Edit tags" is in that menu;
  the pencil each row carried is gone. The artists are a grid of portraits.
- **Removing a podcast's download, deleting an episode and ending a
  subscription are in a menu**, under the same conditions as before.
- **Space presses the button a key brought the focus to**, instead of always
  playing or pausing. After a click or a tap it still plays or pauses.
- Favourites and the history are read through `POST /api/v2/catalog/lookup`,
  five hundred tracks a request, instead of one request for each track.

### Fixed

- The focused row of a long list no longer stops under the player.
- The groups of the Duplicates page no longer touch each other, and on a phone
  the selection bar of Folders pins itself under the header instead of behind
  it.
- A radio station without an image shows its sign again.
- The logo is written as text when its file does not load, as it does not
  offline in a browser that never drew it.

## [2.6.0] — 2026-12-30

The schema gains columns: `credential_expires_at` on `session` and
`oauth_authorization`, `authorizing_token_id` on those two and on `api_token`,
`expires_at` on `now_playing`, `enrich` on `library`, `revision` on
`play_queue`, and `publication_blocked` and `publication_blocked_at` on
`worker_job`, `directory_id` and `added_by` on `podcast_channel`,
`requested_by`, `requested_as` and `download_id` on `podcast_episode`,
`file_from_disk` on `library`, and `version_of`, `version_count` and
`version_pinned_at` on `track`; and
seventeen tables, `library_folder_disk_source`, `library_folder_tag_source`,
`managed_file_removal`, `worker`,
`library_worker_grant`,
`library_job_policy`, `worker_job`, `worker_request`, `worker_job_event`,
`worker_upload_session`, `worker_publication_file`, and
the six RFC-032's enrichment will keep: `musicbrainz_album_decision`,
`musicbrainz_track_match`, `musicbrainz_album_fill`, `musicbrainz_track_fill`,
`musicbrainz_track_credit` and `musicbrainz_artist_decision`.
Going back to 2.5.1 requires restoring a backup.

**A track a library holds twice is listed once** (RFC-036). When a library
has the same track of the same album in two files, one of them stands for
both wherever music is browsed: an album's tracks with its count and its
duration, an artist's top songs, a genre, search, the mixes, smart playlists
and the folders, in `/api/v2` and in the Subsonic API alike. **An album's
`song_count` and `duration_ms` drop at the first boot by the duplicates they
counted.** Every file still answers by its own id: a stream, a favourite, a
rating, a playlist somebody filled and the history are untouched, and so are
the `highest`, `frequent`, `recent` and `starred` orders of
`GET /api/v2/songs`. A track carries two new fields, `version_of` (`null` on
the track that stands for its group and on a track alone) and
`version_count`; `GET /api/v2/libraries/{library_id}/tracks`, the listing a
mirror rebuilds from, still answers every file, with those two fields. A
client that draws its own lists from that listing shows one row by keeping
the tracks whose `version_of` is `null`. Six routes come with it:
`GET /api/v2/tracks/{track_id}/versions`,
`GET /api/v2/libraries/{library_id}/duplicates`, `PUT` and
`DELETE /api/v2/tracks/{track_id}/preferred`, and
`GET /api/v2/tracks/{track_id}/file/removal` with
`DELETE /api/v2/tracks/{track_id}/file`. No element or attribute is added to
the Subsonic façade.

**A library says whether its scans file what they find.** A library carries
`file_from_disk`, on by default and on existing libraries too, which its owner
or an administrator changes through `PATCH /api/v2/libraries/{library_id}`.
The same route answers a new code, `422 library_not_writable`, when it is
asked to open to uploads a library whose folder the server cannot write in.

**A playlist has a cover.** Every playlist payload carries `cover_version`,
`null` when there is nothing to compose one from, and
`GET /api/v2/playlists/{id}/cover` answers the image, with that value as its
`ETag`.

**The web sign-out can be refused.** `POST /api/v2/web/auth/logout` reads an
optional header, `X-WaveFlow-Account`, the id of the account the page shows.
With it the session is ended only when the browser's cookie is that account's
live one; otherwise the route answers `409 session_changed`, ends nothing and
keeps the cookies. A value that is not an account id is `422`. Without the
header the route answers as it did, except that a sign-out that could not be
written (`503`) no longer expires the cookies.

**`GET /api/v2/web/auth/methods` answers `public_url`** when the server has
`WAVEFLOW_PUBLIC_URL` set: the one origin the browser sign-in is accepted at,
for a native client to open the browser on.

**One response grows one field.** `GET /api/v2/tracks/{track_id}` answers
`musicbrainz_credits`, a list that is empty for a track MusicBrainz credits
nobody on. No listing carries it.

**The native sign-in identifies its issuer** (RFC 9207). The redirect that ends
`/authorize` carries `iss`, the origin the browser is on, when the person
approves and when they refuse, and `GET /api/v2/web/auth/methods` answers
`authorization_response_iss_parameter_supported`, always `true`. Existing
clients remain compatible. A client that validates the issuer follows the API
guide, and rejects an unexpected issuer, or a missing one when the server
announces the parameter. **One kind of
`redirect_uri` is no longer accepted**, whether or not the client reads
`iss`: one whose query already names `code`, `state`, `error`,
`error_description` or `iss`. `POST /api/v2/oauth/authorize` answers it with
`422`, and the `/authorize` page says the request is invalid without calling
the API. A client that uses such a name in its own query has to change it.

**One request grows one parameter.** `GET /api/v2/playlists?summary=true`
answers each playlist without `songs`, with `song_count` and `duration_ms`.
Without it the listing is what it was.

**The queue gains a revision.** `GET /api/v2/queue` answers `revision`, and the
journal's `queue` event carries it in its payload. `PUT /api/v2/queue` takes an
optional `revision` and answers `412 queue_revision_moved` when the queue has
moved past it; a write that names none is what it was.

**Two routes refuse a credential they let through.**
`PUT` and `DELETE /api/v2/tracks/{track_id}/canvas` answer `403` to a
credential that may only read, with no body. A credential that writes, an
unrestricted session included, is answered as before.

**One code is new on three routes.** `POST /api/v2/scrobbles`,
`GET /api/v2/tracks/{track_id}` and `GET /api/v2/tracks/{track_id}/lyrics`
answer `track_not_found` where they answered `not_found`. The status is still
404. A client that compares the code of the two reads must accept both. For a
queued listen the two are not the same: `track_not_found` is about the track,
and `not_found` may be a path that is not served.

**Seven routes are new.** `POST /api/v2/catalog/lookup` reads tracks, albums and
artists by id, up to 500 of each, in the shapes of the browse routes.
`POST /api/v2/libraries/{library_id}/folders/from-disk` files a library's
unfiled tracks into folders that mirror their folders on disk. Under
`/api/v2/radio/directory`, `GET` says whether the radio directory is on,
`GET /stations`, `GET /tags` and `GET /countries` browse it, and
`POST /stations/{directory_id}` adds one of its stations to the account's
list. The Subsonic API is unchanged.

**Six routes serve external workers** (RFC-033, its first step). Under
`/api/v2/admin/workers` an administrator lists, registers, changes, disables
and deletes the programs that run beside the server, and gives one a new
token. A worker authenticates with a `wfw_` token of its own, which opens
nothing but the routes under `/api/v2/worker/`, mounted while
`WAVEFLOW_WORKERS` is on: `hello`, the call that agrees on a protocol version
and records the capabilities it implements, and the job calls below.

**Sixteen routes give workers work** (RFC-033, its second step). A library's
owner or a manager grants workers capabilities under
`/api/v2/libraries/{library_id}/workers/{worker_id}`, says under
`/job-policies` whether a member may ask for a kind of job, and reviews,
approves, refuses and cancels jobs under `/jobs`; approving a release freezes
the edition and its tracklist, and approving a job that named no edition with
one another job already fetches merges their requests into that job. A member asks for a record, follows and
withdraws their requests under `/api/v2/requests`. A worker claims jobs,
heartbeats and reports under `/api/v2/worker/jobs`, every call naming its
attempt; a lease run out requeues the job, three times at most. A job that
ends in a delivery is handed only to a worker that declares and is granted
`library:deliver` beside the kind, in a library that accepts uploads: one
granted the kind alone could fetch a record and not hand it over, and would
take the job from a worker that could. `hello` now
answers the capabilities in force, library by library. One kind is offered,
`acquire.release`.

**Four routes take a worker's files** (RFC-033, the first half of its third
step). Under `/api/v2/worker/jobs/{job_id}/uploads` and
`/api/v2/worker/uploads/{session_id}` a worker offers the files of its
attempt, sends them in fragments and ends each one, as a member does through
RFC-008, every call checking again that its attempt holds the job and that
the library grants it `library:deliver`. A completed file is staged, visible
nowhere, until the manifest of the next half publishes the job's files
together; a job's files share a ceiling of ten gibibytes, and an attempt that
ends takes its files with it. Approving a release job now names the edition
alone: the server reads it from MusicBrainz, refuses an edition of another
release group than the one asked for, and freezes the tracklist MusicBrainz
lists, each track with its MusicBrainz identifier. With `WAVEFLOW_WORKERS` on,
the MusicBrainz client is built whatever `WAVEFLOW_MUSICBRAINZ` says.

**A worker's files are published** (RFC-033, the second half of its third
step). A worker reports `succeeded` with a manifest naming each file it
delivered and the track of the edition it is; the server checks it against
what the attempt staged and the frozen tracklist, and from then publishes
exactly that manifest, whatever happens to the worker or its grant. The files
move to their final paths and the tracks appear together in one transaction,
none of them before; a scan in the meantime writes no track for a file
already moved, and a server stopped in the middle finishes at boot. A job and
its requests say how many tracks of the edition were delivered and which are
missing. A publication that cannot go on — a final path holding other bytes, a
disk that refuses — stays blocked with its reason, and the library's owner or
a manager retries or abandons it under
`/api/v2/libraries/{library_id}/jobs/{job_id}/publication/`. A library's
policy for a kind can now be `auto`: a job naming its edition is queued as soon
as the server has read it from MusicBrainz.

**Two routes look a record up** (RFC-033, the first half of its fourth step).
`GET /api/v2/catalog-search/releases` searches MusicBrainz through the server
for the editions of a record, by title and optionally by artist and release
group, and `GET /api/v2/catalog-search/releases/{release_mbid}` answers one
edition with the tracklist an approval would freeze. They are open to a member
of a library where releases can be asked for and to an owner or a manager of
any library; one search runs at a time for an account, since every one takes a
turn of the single request a second MusicBrainz allows the whole server.

**A client can ask what may be requested** (RFC-033 decision 9).
`GET /api/v2/capabilities` lists, for each library the caller belongs to, the
job kinds a member may ask for there, a kind whose policy is not `off` and
that a granted worker could fetch and deliver, and whether such a worker
called the server in the last five minutes. A client offers to ask where a
kind is listed.

**Six settings are new.** `WAVEFLOW_RADIO_DIRECTORY`, off by default, lets the
server browse radio-browser.info for its members. `WAVEFLOW_WORKERS`, off by
default, mounts the routes a worker calls; the registry is kept either way.
`WAVEFLOW_MUSICBRAINZ`, `WAVEFLOW_MUSICBRAINZ_FIELDS`,
`WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` and
`WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS` govern the MusicBrainz enrichment,
off by default.

**A library's artists are compared with MusicBrainz** (RFC-032, its sixth
step). Once the albums are done, a pass asks about each artist: by the
identifier its files carry, else by the artist a matched album credits alone
under this very name, else by a search. What is found waits, and an artist is
never applied on its own, whatever `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` says. Six
routes under `/api/v2/libraries/{library_id}/enrichment/artists` page them and
accept, refuse, undo and retry one, and accept together those an album vouches
for. The status of a library gains `artists`, its counts by state.
Accepting together names the artists it was confirmed on (`token`, the
status's `artists.credited_token`) and accepts those or nobody; looking
again names the row that was read (its `state`, candidate and `updated_at`) and takes back no decision
made since.
In the web client, Maintenance › MusicBrainz gains an Artists list beside the
albums', each row with what tells the candidate from its namesakes and where
it comes from, and an accepted artist's page shows those facts.
`GET /api/v2/artists/{artist_id}` answers an accepted artist's facts as
`enrichment.musicbrainz`, `null` otherwise. The schema gains
`release_artist_id` on `musicbrainz_album_decision`, and
`musicbrainz_artist_decision` is built again to hold an artist nothing was
found for. An artist's name is sent to `musicbrainz.org` when nothing says
which MusicBrainz artist it is; the privacy guide has the detail.

**`getAlbumInfo` and `getAlbumInfo2` answer an applied release** (RFC-032, its
seventh step). For an album whose files name no release, their `musicBrainzId`
element is the release of the album's applied MusicBrainz match; the files
still come first, and a match that waits or was undone answers nothing. No
element or attribute is added to the Subsonic façade, `album`'s own
`musicBrainzId` stays what the files say, and an instance that never
applied a match answers as before.

**A matched album with no cover is given one** (RFC-032, its fourth step). The
front cover of the release an applied album is matched with, or of its release
group when the pressing has none, from the Cover Art Archive: over https only,
every redirect followed by the server and held to the archive's hosts. It is
kept as the genres and the dates are: a cover found in the files takes its
place, and undoing the match takes it back. A song with no cover of its own
answers it as its `artwork_hash`, in `/api/v2` and as `coverArt` in the
Subsonic API, and `getCoverArt` resolves a song's identifier to it. The
identifier of the release is sent to `coverartarchive.org`, and the image is
read from `archive.org`; the privacy guide has the detail. Leaving `covers` out
of `WAVEFLOW_MUSICBRAINZ_FIELDS` asks for none.

**A matched album gives its tracks their credits** (RFC-032, its fifth step).
Who wrote, played and recorded a track, as MusicBrainz has it for the recording
the track was paired with: at most forty names a track, each with its role and,
where there is one, the instrument. They are kept beside the catalogue and are
names only, so no artist is made of a session player, and the file's own
credits are left as the scan wrote them. A track's properties in the web player
list both, each under its own heading; until now they listed neither. Undoing a
match takes its credits back with the rest. Leaving `credits` out of
`WAVEFLOW_MUSICBRAINZ_FIELDS` gives none, and takes none back.

An album applied before this version has no credit, since the server did not
keep them. The background pass reads its release once more, one request an
album at the usual pace, and gives them without weighing the match again: an
album someone accepted while it was doubtful stays applied.

**A library's albums can be completed from MusicBrainz** (RFC-032, its second and
third steps). With `WAVEFLOW_MUSICBRAINZ` on, an owner or a manager enrols a
library in Maintenance › MusicBrainz, and a background pass finds the release
each album is, at one request every 1.1 seconds. The matches wait there, the sure
ones apart: accepting one gives the album the genres, the year and the original
release date its files leave out. A tag and a correction always win over what was
filled, no file is written, and a match can be undone whole. Nothing is applied
without being accepted unless `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` is on. An enrolled library sends its album titles and
artist names to `musicbrainz.org`; the privacy guide has the detail, and the API
guide the routes.

### Security

- **Placing or removing a canvas takes a credential that writes.**
  `PUT` and `DELETE /api/v2/tracks/{track_id}/canvas` asked the credential
  for no more than a read, so an API token limited to reading replaced and
  deleted the loops of the tracks its account manages. Both now answer `403`
  to such a token, before the body is read. The account's own rights are
  unchanged: an unrestricted session, and a token that writes, do what they
  did. A session paired through a reading token is limited as that token is.
- **A session an expiring API token authorized expires with it.** An API
  token with a deadline could pair a device through the native consent, and
  the session that came of it refreshed on its own deadlines: it outlived the
  token for as long as it was used. The grant and the session now carry the
  token's deadline, every refresh is capped by it, and what the session
  authorizes or mints in turn inherits it. Sessions paired this way before
  the upgrade keep no record of their token and are not capped; an
  administrator setting the account's password ends every session it holds.
- **Revoking an API token ends what it authorized.** The devices it paired,
  the tokens it minted, and what those paired or minted in turn kept working
  after it was revoked, since nothing recorded where they came from. Each now
  names the token it descends from, and a revocation reaches all of them at
  once, along with any consent the token gave that was not yet redeemed.
  Deleting an account does the same for every token it held, so what an
  administrator's token minted for another account ends with the
  administrator's account. Credentials made before the upgrade carry no such
  record and are not reached.
- **Advisories are read every day, for `main` and for the latest release.**
  2.5.0 carried a `serde_json` that three advisories named the day after it
  shipped, and it took eleven days to replace, because nothing was looking: an
  advisory is published against code that has not changed. A daily workflow
  now audits both lock files against the RustSec database and opens an issue
  when one is named; an audit that could not run opens a different one and
  closes nothing. A pull request that changes `Cargo.lock` is audited before
  it merges. What is accepted is `.cargo/audit.toml`, each entry with its
  reason, the date it was last reviewed and what would reopen it.
- **The administration route no longer mints a token past its caller's
  deadline.** `POST /api/v2/admin/users/{username}/tokens` gave a token without
  an expiry whatever asked for it, so an administrator signed in with an
  expiring token could name their own account there and get one that never
  expired. It is bounded by the caller now, as `POST /api/v2/api-tokens` was.
- **Every route that takes a body asks who is calling before it reads it.**
  Sixty-seven routes of `/api/v2` read the body they were sent, and parsed it
  when it was JSON, before they looked at the credential: a caller with no
  session reached the JSON parser on the way to its 401, was answered 400,
  413, 415 or 422 when the body could not be read, and on the routes with a
  raised ceiling — an upload's fragment, a worker's, a canvas, an artist's
  image, lyrics, a playlist file — had the server hold up to that ceiling for
  it. They answer 401 now, and 403 to a credential that may not do what the
  route does, without asking for a byte of the body. A caller the route
  admits is answered as before. Two answers move for a caller it does not:
  `DELETE /api/v2/account/oidc` without a session answers 401 where it
  answered 404 while no provider is configured, and a path that cannot be
  read answers 401 or 403 before its 400. The routes whose body is the
  credential — sign-in, refresh, setup, `POST /api/v2/oauth/token`, the two
  of the provider's flow — and the Subsonic API are unchanged.

### Added

- **A scan files what it finds, and a received track is filed by its tags**
  (RFC-036, #588). A library's music sat in *To sort* until someone pressed
  "File by disk folders", and a file received from a client had no place at
  all. Every scan that completes now files the unfiled tracks into folders
  that mirror the disk, and moves nothing somebody filed. A track received
  under `.waveflow-managed` goes where its album's filed tracks are when they
  share one folder, and otherwise under `<album artist>/<album>`; one with no
  album or no album artist stays in *To sort*. An upload and a worker's
  delivery are filed as they are committed. **An existing library is filed at
  its next scan**; the switch is under Settings › Administration, and the
  operations guide has "What a scan files".
- **One version stands for a track held twice, and a manager may choose
  which** (RFC-036, #589, #590). Two files are versions of one track when
  they are the same track of the same album and their lengths are within
  three seconds. The one shown is the lossless one over the lossy one (a
  lossless file measured as carrying a lossy signal counts as lossy), then
  the higher sample rate and bit depth or bitrate, then a file on disk over
  one the server received, then the older. An owner or a manager pins another
  one, and the pin wins over every rule. The groups are drawn again at the
  end of a scan, at boot, and when an upload, a delivery, a measurement or a
  correction touches one.
- **A duplicate the server received can be deleted** (RFC-036, #595, #599,
  #600). Only a file under `.waveflow-managed`, that has another available
  version, and for the library's owners, managers and administrators: never a
  file the operator put on disk, and never the last version. The route first
  says what would go with it, the favourites, ratings and playlist entries
  over every account. The track is deleted first and its file after, outside
  the server's one writer, so a disk that does not answer holds no other
  write; a file the disk did not let go of is tried again by the upload
  sweeper and at boot.
- **The web client shows a track's versions and a library's duplicates**
  (RFC-036, #601). A track's properties list its versions, each with its path
  and its measured quality; Maintenance gains a Duplicates page for the
  library's owners and managers, with the pin and the deletion, which names
  what it takes before it is confirmed.
- **A playlist's cover is composed from its first albums** (#580, #581), as
  the desktop application composes one: one cover fills the image, two and
  three stand side by side, four make a grid. The web client's playlists page
  becomes a grid of tiles with those covers, and a playlist's owner can drag
  a row to another place.
- **The web client's genres are labels in a grid** (#582), as many across as
  fit, where the page was a list on two columns.
- **A phone can sign out of the web client, and the consent of a native
  sign-in names its account** (#592, #593, #594, #602). The More sheet shows
  the account and a way to sign out; the `/authorize` page says which account
  is about to be linked to the application, and offers to use another.

- **A podcast is found in a directory, and any account may subscribe to it**
  (RFC-034, #498; the server's half, the web client's Discover tab follows).
  With `WAVEFLOW_PODCASTS` on, `GET /api/v2/podcasts/directory/search` and
  `…/chart` list shows from the iTunes podcast directory, asked by the server
  and never by the browser, in the country
  `WAVEFLOW_PODCAST_DIRECTORY_COUNTRY` names (`us` by default); and
  `POST /api/v2/podcasts/directory/shows/{id}/subscription` subscribes to one
  by the directory's id, for everybody on the server. **That route is every
  enabled account's, which amends RFC-025**: until now only an administrator
  could add a channel. An account that is not one is held to twenty
  subscriptions an hour, fifty channels standing, 250 of the instance's 500
  for such accounts together and sixty an hour, and a show already followed
  answers its channel rather than an error. Pasting a feed, removing,
  refreshing and downloading stay an administrator's, and nothing changes
  over Subsonic. **Subscribing downloads no episode**, so an account that
  subscribes cannot listen until an episode has been downloaded, which the
  next entry opens to every account. The directory has no switch of its own: turning podcasts
  on now also means the server may contact `itunes.apple.com` and, for
  pictures, the directory's image host under `mzstatic.com`; the privacy guide
  says what each is sent. A listing never carries a feed address.

- **Any account may have a podcast episode downloaded, and give its copy
  back** (RFC-035, #571). `POST
  /api/v2/podcast-episodes/{id}/download` was an administrator's and is now
  every enabled account's, **which amends RFC-025**. An account that is not
  an administrator asks only for episodes of a channel the podcast directory
  knows — **a channel added by its feed address, a private feed above all, is
  untouched: its episodes are still downloaded only when an administrator
  asks** — and is held to a share of its own
  (`WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES`, 2 GiB), a share for such accounts
  together (`WAVEFLOW_PODCAST_LISTENERS_QUOTA_BYTES`, 10 GiB), ten downloads
  an hour and two episodes waiting. Either setting at `0` leaves downloads to
  administrators, as before. A new route, `DELETE
  /api/v2/podcast-episodes/{id}/download`, gives a copy back without deleting
  the episode, for the account that asked and for administrators; deleting an
  episode stays an administrator's, and what one deleted does not come back
  through another account. Nothing is evicted when a share or the quota is
  full. **An episode grows three fields**, `requested_by_me`, `can_download`
  and `can_remove_download`, and `GET /api/v2/podcasts` grows `downloads`.
  One download still runs at a time, and an administrator's now goes ahead of
  the others'. Each download answers for its own attempt, so a copy given
  back and asked for again while the first download runs is never recorded
  under the wrong account, and a download whose copy was given back, or whose
  episode was deleted, stops within a second instead of running to its end.
  When it starts, the server removes from the podcast folder
  any episode file no stored episode names, and never forgets an episode
  because its file is missing; a command line no longer resets
  the downloads of a server running beside it. Giving a copy back, and
  deleting an episode, answer `503` and change nothing when the file cannot
  be removed. Subsonic is unchanged:
  `downloadPodcastEpisode` and `deletePodcastEpisode` stay held to
  `podcastRole`. **The podcasts page of the web client** shows each account
  the buttons the server says it may use — Download, Remove the download,
  and Delete to an administrator — with its share to an account that is not
  one, a sentence for each refusal, and an open show read again while one of
  its episodes downloads.
- **A podcast download says how far it has got.** While an episode is the
  one being downloaded it carries `downloaded_bytes`, and
  `download_total_bytes` when its host said how large the file is; an episode
  waiting behind another carries neither. The podcasts page of the web client
  shows a bar and a percentage in place of the word alone, what has arrived
  when the length is unknown, and says of an episode behind another that it
  is waiting.

- **A library's requests are decided in the web client** (RFC-033, the first
  half of its fourth step). Maintenance gains a section, Requests, for a
  library's owners and managers: whether records can be asked for and whether
  each request waits for an approval, what each registered worker may do in
  the library, and the jobs themselves. A job is approved with its edition,
  chosen from the ones MusicBrainz lists for the record or pasted by its
  address, refused, or stopped; a publication that stopped says why and is
  tried again or abandoned.
- **A member asks for a record from the web client** (RFC-033, the second
  half of its fourth step, with the web work of #503). Where the active
  library takes requests and a worker could fetch and deliver one, a search
  ends with *Not in your library?*: MusicBrainz is searched on a button for a
  record by its title, and its artist to narrow it, the records the library
  does not seem to hold are listed, and each is asked for with a note for
  whoever decides. *My requests*, in the rail, follows each request to its
  end and withdraws one still under way.
- **A grant write can name the grant it replaces** (RFC-033 decision 3).
  `PUT /api/v2/libraries/{library_id}/workers/{worker_id}` replaces a worker's
  whole grant, so a manager who changed one capability from a reading another
  manager had since narrowed handed back what was taken away. The body takes
  an optional `expected`, the grant as it was read: when that is no longer
  the grant, nothing is written and the answer is 412
  `worker_grant_moved`. A body without it
  replaces the grant as before. The web client sends it, and makes its one
  change again on the grant as it stands.
- **A track that is gone is told from a route that is missing** (#538). A
  scrobble naming a track the account cannot see answered `404` `not_found`,
  word for word what a path no route handles answers. A client with listens
  to deliver had to choose between emptying its queue in front of a server
  that lacks the route and keeping a deleted track's listen for ever. The
  scrobble says `track_not_found` now, and so do a track and its lyrics
  read by id.
- **A queue write can name the queue it replaces** (#515, RFC-033 decision 8).
  A client that sent its empty queue late, after coming back online, erased
  the queue another device had saved meanwhile: the last write won, whoever
  wrote in between. The queue now has a revision, which every write moves by
  one from every surface, Subsonic's `savePlayQueue` included, and
  `PUT /api/v2/queue` refuses a write naming a revision the queue has moved
  past, writing nothing. A replayed write still answers its first answer.
- **Tracks, albums and artists by id, in one request.** The sync journal names
  favourites, ratings and history by id alone, and a native client had to read
  each one by its own request to show it: three hundred favourites, three
  hundred requests. `POST /api/v2/catalog/lookup` answers up to 500 ids of each
  kind at once, leaving out the ones the account cannot see.
- **File a library by its folders on disk.** A library already sorted in
  folders opened with every track in To sort, and the folders had to be made
  again by hand. "File by disk folders", on the Folders page, makes a folder
  for each one the tracks sit in on disk and files them there, after saying
  what it will do. No file moves, and a track already filed stays where it
  is. Run again, it reuses the folders it made, even renamed, and files only
  what is new. Two disk folders whose names differ only by case get a folder
  each, the second named with a suffix. A track deeper than 16 levels is
  filed in its folder's ancestor at the sixteenth. Tracks at the library's
  root, tracks in a `Clips` folder, received files, and tracks whose folder
  cannot be made stay in To sort, and the report says how many and why. A
  folder cannot be made past the library's 5,000-folder cap, nor under a
  filed folder that has been moved to the sixteenth level: the depth is the
  tree's as it stands, not the disk's.
- **Find a radio station instead of typing its address.** With
  `WAVEFLOW_RADIO_DIRECTORY` on, the Radio page lists stations from
  radio-browser.info, the most played or trending, by genre, by country or by
  name, and plays one or adds it in one click. The server asks the directory,
  never the browser, and keeps its answers a while so a list paged back and
  forth asks nothing again; past that, each account may send it 200
  questions an hour. An added station is an ordinary one, saved with the
  address the listener was shown, its image fetched once. A station this browser cannot play, an HLS stream where the
  browser does not play HLS or a clear-text stream on an https page, is
  marked rather than offered. Typing an address still works. The privacy and operations guides
  say what is asked and when.

### Changed

- **Building from source needs Rust 1.101 or later.** `rust-toolchain.toml`
  pins the compiler of every check, build and release to 1.101.0. The Docker
  image and the archives are built with it.
- **The dependencies are brought up to date within their ranges**, in
  `Cargo.lock` and `bun.lock`. `openidconnect` 4.1.1 accepts `rsa` 0.10, so
  the server no longer carries `rsa` 0.9 and the advisory accepted for it
  (RUSTSEC-2023-0071, which never applied: the server holds no RSA private
  key) leaves `.cargo/audit.toml`.
- **The server's dates are read and written by `jiff`, no longer by
  `chrono`**, which is unmaintained (RUSTSEC-2026-0543, #543). Nothing a
  client is sent changes: the dates of the Subsonic API keep their exact
  text. A few dates that were refused are now read: a podcast feed's or a
  `Retry-After`'s in the zone `UTC` or an unknown one, and RFC 3339 without
  its seconds or without the colon of its offset. Two are refused that were
  read: one with more than nine digits of a second, and one past the year
  9999. `chrono` stays in the lock
  file through `waveflow-core`, `oauth2` and `openidconnect`;
  `docs/analyses/chrono-to-jiff.md` has what was measured.
- **Long lists no longer freeze the web player.** The albums, tracks, artists
  and playlists of a large library were all drawn at once, and the two buttons
  of every album card blurred what lay behind them whether or not they showed.
  A list now draws the rows on screen, and a card blurs only while its buttons
  show (#553, #554).
- **Playlists open without freezing the web player.** The list of playlists
  showed every playlist with every track: some 100,000 elements and 2.6 MB of
  JSON for an account with a few long ones, and the page froze for up to
  12 seconds each time it was opened, a second for each star clicked. Each
  playlist is now a card with its count and length, opening onto a page of its
  own, and a long list of tracks is drawn 200 rows at a time as it is
  scrolled, wherever one is shown.
- **`getPlaylists` counts instead of loading.** Subsonic clients list
  playlists by name, count and length, and the server resolved every track of
  every playlist to answer them. It counts them in one query now; the answer
  is unchanged.
- **waveflow-core is pinned to its `v2.5.0` tag**, from `v2.4.0`, for the
  podcast directory it carries (RFC-034, #498); nothing asks it yet. What the
  server reads of the core is as it was: the scanner, the tag and cover
  readers, the text decoder, the MusicBrainz client and the matching are
  unchanged between the two tags, and the DSD reader changed in its comments
  only. The build gains `symphonia-format-mkv`, which the core registers for
  the sound of a music video alone and never for a track, and moves `resvg`
  to 0.51, `rusty_aac` to 2.3.0 and `wavicle` to 0.2.0. The core's LAN
  listener is behind a feature the server leaves off.

### Fixed

- **A sign-out the server did not confirm is no longer presented as one**
  (#607, #608). The web client dropped its session, and deleted the tracks
  kept for offline listening, whatever the server answered: after a sign-out
  that never arrived, the browser's cookie still signed the same account in.
  It now keeps both until the server has ended the session, and says when it
  could not. A sign-out also ended whichever session the browser's cookie
  named, which another tab may have replaced since the page was drawn: it now
  names its account, and ends that one or nothing. Two cases remain, both
  needing two tabs at work within one request, and are followed in #607.
- **A library is opened to uploads only on a folder the server can write in**
  (RFC-036, #587). A library opened on a folder the server's account cannot
  write to accepted the setting and failed the first transfer with a `503`.
  The folder is now tried when the library is opened, and when an open
  library is moved; one that refuses keeps it closed. At boot, an open
  library that cannot be written is a warning in the log.
- **A cached encode pruned under a request is no longer a `404`** (#585). A
  request for a transcode already in the cache checked the file was there,
  then opened it by name; a pruning pass in between left it unanswered. The
  request now reads from the handle that found the file.
- **A name with no letter or digit in it no longer ends the scan** (#583). An
  album called `░█░█░░█░█░█░`, an artist called `!?!` or a genre of symbols
  folded to an empty matching key, which the catalogue refuses, and that
  refusal failed the scan of the whole library at that file, every time. Such
  a name is now keyed on itself, so two of them stay two, and a filter by that
  genre finds it. No stored key changes. Beyond that name, a file whose row a
  constraint of the catalogue refuses is now reported among the scan's errors
  and the scan goes on to the next file; a track that was already there stays
  as it was last written.
- **A relative path that opens with `file:` names one file** (#552). SQLite
  reads a file name that opens with those five bytes as a URI, so a relative
  data directory or bundle path of that shape was one file to SQLite and
  another to the file system: a database away from its key, and a backup that
  reported success for a bundle with no database in it. Such a path is now
  handed to SQLite as a file name. An installation that ran on one has its
  database where SQLite read the name: the server refuses to start beside it,
  and says where to move it. An absolute path was never read that way.
- **`database restore` leaves no write-ahead log behind.** A server that was
  killed leaves `waveflow.db-wal` beside the database, and the restore moved
  the database and its key aside and nothing else: SQLite then replayed that
  log over the database just restored, so writes of the database being
  replaced came back into the one from the bundle. The log now goes into the
  `pre-restore-<epoch ms>/` directory with the database it belongs to, and a
  restore from such a directory reads through it, so what was set aside is the
  previous database whole and not that one less its last writes.
- **A fragment the disk refused is no longer confirmed.** A received
  fragment was synced to disk without first collecting the result of its
  write, and tokio holds such an error back for the next call: an upload could
  be told a fragment was safe that the disk had refused. The write is flushed
  first now, and a refused one answers 503 so the client sends it again.
- **An upload's commit called again goes on from where the first stopped.**
  A commit moves the received file to its final name before it reads it and
  writes its track. When a step after that failed, a second
  `POST /api/v2/uploads/{session_id}/commit` found no staging file, took the
  transfer for an empty one and dropped the session: the file stayed under
  its final name with nothing that remembered it, for good when it was one
  the catalogue cannot read. A commit called again now finds the file where
  the first left it, hashes it again and goes on, so a commit that failed on
  a passing cause succeeds when repeated; and a commit runs to its end when
  its request times out or the client goes away, instead of stopping between
  the file and its track.
- **A listen no longer clears what is playing.** A listen counts some twenty
  seconds into a track, and it cleared the account's now-playing whatever
  track it was for: the track still playing left `GET /api/v2/now-playing`
  and `getNowPlaying` after twenty seconds, and a listen delivered late from a
  client's queue cleared the one playing then. A listen leaves it alone now,
  and an entry ends by itself with its track's duration and a minute's margin,
  counted from when the server received it and fixed then, so a player that
  stopped is not listed for ever.
- **A search finds "Simon & Garfunkel".** A query was asked of the index
  word for word, and the index holds letters and digits: the `&` of a name, the
  `+` of *Florence + the Machine* or a lone `-` is in no row, so a query
  holding one answered nothing for music the library held, on
  `GET /api/v2/search`, on a track listing filtered by `q` and on `search2`
  and `search3`. A word made of signs alone is left out of the question now,
  and a query of nothing else answers an empty result (#527).
- **An album whose sort title or MusicBrainz identifier changes is
  announced.** `GET /api/v2/libraries/{id}/events` gave an album an event
  when the scan rewrote its row, and these two columns are derived afterwards
  by a pass that recorded nothing: a retag of `ALBUMSORT` alone left an
  incremental client with the old sort title, and an album read between its
  arrival and that pass kept an empty identifier. The pass writes only the
  albums whose value moves now, and each one emits an `album` event, with no
  origin device (#522).
- **"Load more" sits apart from the list it pages.** The button that loads
  the next 200 tracks touched the last row on the Folders, Songs, Attention
  and Quality pages, and read as part of the table. It has a space of its own
  above it now.

## [2.5.1] — 2026-12-17

A security release. No response changes shape, the schema is 2.5.0's, and
no source file of the server changes: only the versions of six dependencies
do.

### Security

- **`serde_json` moves from 1.0.154 to 1.0.157**, for three advisories
  dated 2026-12-06. One concerns this server:
  [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html),
  in which a crafted JSON document read as a free-form value gets past the
  parser's nesting limit and overflows the stack, which ends the process.
  The server reads such a value from a request body in one place, the
  `rules` of a smart playlist (`/api/v2/smart-playlists`, its `preview` and
  `/api/v2/smart-playlists/{playlist_id}`), and it reads the body before it
  looks at the session: a request with no account reaches the parser, within
  the 16 KiB a body may weigh there. Whether a document that small can end
  the process was not measured. The server reads a free-form value from
  other sources too:
  what `ffprobe` says of an uploaded canvas, and the answers of the identity
  provider and of Last.fm. No crash was provoked: these places are named
  from reading the code. The other two,
  [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html)
  and
  [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html),
  are about `RawValue` read from a map and about maps keyed by a boolean,
  and the server's own code does neither; its dependencies were not read
  for them.

### Changed

- **Five crates leave yanked versions.** `serde`,
  `serde_core` and `serde_derive` move from 1.0.229 to 1.0.230, `ecdsa`
  from 0.17.0 to 0.17.1 and `pin-project-lite` from 0.2.18 to 0.2.19. No
  advisory names them.

## [2.5.0] — 2026-12-05

The schema gains a table, `session_id_token`, and a trigger on `session`, so
going back to 2.4.0 requires restoring a backup.

**One response grows one field.** `GET /api/v2/web/auth/methods` answers
`autostart`, `true` only when passwords are off and `WAVEFLOW_OIDC_AUTOSTART`
is set, wherever the request comes from: a client also checks
`oidc.available_here` before it starts a sign-in on its own.

**The web sign-out may return a body.** With `WAVEFLOW_OIDC_END_SESSION` on,
`POST /api/v2/web/auth/logout` answers `200` with `end_session_url` for a
session the provider opened, when the provider's discovery document names an
`end_session_endpoint`; otherwise `204`, as before. The server reads that
document, kept for up to an hour, and never contacts the endpoint itself.

**A library root is refused where it was accepted.** Creating or moving a
library answers the usual `422` validation error for a root that holds one of
the server's own folders.

### Added

- **The provider-only mode can skip its button.** With
  `WAVEFLOW_OIDC_AUTOSTART=true`, the sign-in page sends the browser to the
  provider at once. It stays put after a sign-out, so a provider that still
  holds a session does not sign the person straight back in, and after a
  refusal, which it shows rather than meet again in a loop. A start that
  fails is said on the page. Off by default, and without effect while
  passwords are on or inside Home Assistant's panel
  ([#486](https://github.com/InstaZDLL/waveflow-server/pull/486), by
  Danguilhen).
- **Signing out can sign out of the identity provider too.** With
  `WAVEFLOW_OIDC_END_SESSION=true`, *Sign out* in a web session the provider
  opened goes on to the provider's `end_session_endpoint`, which ends its own
  session and comes back to `/login`. Before, the next person at that browser
  was signed straight back into the previous account by the provider. The
  ID token of each such session is kept, encrypted under the instance key,
  to name it, and deleted when the session ends. Only the web player does
  this, and only with a provider that supports RP-Initiated Logout. Off by
  default: ending the provider's session may sign the person out of other
  applications that share it
  ([#489](https://github.com/InstaZDLL/waveflow-server/issues/489),
  [#491](https://github.com/InstaZDLL/waveflow-server/pull/491)).

- **A Nix flake.** `nix build github:InstaZDLL/waveflow-server` builds the
  server, web client included, with the sandbox on; the binary finds the
  FFmpeg of its closure, and the version is Cargo.toml's. `nixosModules.default`
  runs it as a service. Built for x86_64 and aarch64 Linux on every pull
  request that could break it
  ([docs/guides/nix.md](docs/guides/nix.md),
  [#495](https://github.com/InstaZDLL/waveflow-server/pull/495), after a first
  flake by Danguilhen in
  [#487](https://github.com/InstaZDLL/waveflow-server/pull/487)).

### Changed

- **Built with Rust 1.100.1, named once.** `rust-toolchain.toml` pins the
  compiler of every check, build and release, as the desktop app does, and
  `rust-version` rises from 1.98 to 1.100. CI used to test on whatever
  `stable` was that week while the image and the archives built on 1.98; a
  check now fails when a workflow, an image or `.gitlab-ci.yml` names another
  version. Building from source needs Rust 1.100 or later
  ([#490](https://github.com/InstaZDLL/waveflow-server/pull/490)).

### Fixed

- **A library can no longer hold the server's own data.** A library whose
  root held the data directory — `/`, the whole file system, say — had the
  watcher answer every write to the database with a
  scan, which wrote to the database again: one core busy for good, and
  requests waiting minutes on the writer. Creating or moving a library now
  refuses a root that holds the data directory, the folders of the database
  and the instance key, or the artwork, transcode cache, canvas or podcast
  folders, over the API, the command line and setup. For a library already
  registered at a folder above one of them, the scan leaves that folder out,
  links into it included, the watcher ignores what happens in it, and each
  scan logs a warning naming the root to move. One registered at such a
  folder itself fails its scans, saying so, until it is moved. A library
  inside the data directory is still allowed, as long as its root neither is
  nor holds one of the server's folders
  ([#492](https://github.com/InstaZDLL/waveflow-server/pull/492)).
- **The Docker Compose files pass the sign-in settings on.** A
  `WAVEFLOW_OIDC_*` or `WAVEFLOW_SUBSONIC_ENABLED` line in `.env` never
  reached the server, since neither compose file named it under
  `environment`; both now do. `.env.example` lists the three switches it
  lacked: `WAVEFLOW_OIDC_ONLY`, `WAVEFLOW_OIDC_AUTOSTART` and
  `WAVEFLOW_OIDC_END_SESSION`.

## [2.4.0] — 2026-12-01

The schema gains two tables, `account_oidc_identity` and
`account_oidc_invitation`, an `origin` column on `session` and on
`oauth_authorization`, and an index on `audit_event(kind, subject_id)`, so
going back to 2.3.0 takes a restore. Every session open before the upgrade is
recorded as `legacy`.

**New routes and codes, for signing in through an identity provider.**
`GET /api/v2/web/auth/methods`, `POST /api/v2/web/auth/oidc/start` and
`/complete`, `GET` and `DELETE /api/v2/account/oidc`, and for administrators
`PUT` and `DELETE /api/v2/admin/users/{username}/oidc` and
`POST …/oidc/invitation`. An account in the administration listing carries
`oidc`, `created_by_provider` and `role_managed_by_provider`. The new refusals
are `origin_rejected`, `password_sign_in_disabled`,
`provider_sign_in_required`, `interactive_session_required`,
`oidc_link_conflict`, `role_managed_by_provider`, `subsonic_disabled`,
`oidc_unavailable_here`, and those of a provider sign-in that did not go
through (`oidc_cancelled`, `oidc_failed`, `oidc_not_allowed`,
`oidc_account_unavailable`, `oidc_setup_closed`, `oidc_unavailable`). The sync
socket now closes with `1008` once its credential ends, or `1011` when it could
not be checked. `DELETE /api/v2/admin/users/{username}` answers `409` for the
owner of a library.

**Two responses grow one field.** `POST /api/v2/setup` answers `library`, the
first library it made (`{ "library_id", "scan_id" }`) or `null`, and
`GET /api/v2/libraries/{id}/settings` answers `accepts_uploads`, which
`PATCH /api/v2/libraries/{id}` now takes. `POST /api/v2/shares` gains a
refusal that only a request through Home Assistant's ingress can meet,
`409 share_address_missing`.

### Added

- **The first library is made at setup.** `WAVEFLOW_MUSIC_DIR` names a folder,
  and the setup screen that creates the first administrator registers it as
  that account's private library, `Music`, and starts its scan. The Docker
  image sets it to `/music`, where the compose file mounts the music: a fresh
  install no longer opens on empty pages, refuses uploads for want of a
  library, and ignores the folders made under the mount until someone types
  the path the compose file already named. A path that is not a directory is
  passed over with a warning, and setup succeeds all the same.
- **An account that reaches no library is told so.** The catalogue's screens
  give way to one message: an administrator is offered the way to
  Administration, anyone else is told the administrator decides.
- **The setup screen gives the command that prints its token**:
  `docker compose exec waveflow cat /data/setup-token`.
- **An administrator opens a library to uploads from the web.** **Accept
  uploads**, in a library's settings under Administration, does what
  `library set-uploads` did alone, through the same write and the same audit
  entry. It waits for no scan, so the first library can be opened while its
  first scan runs. Both now audit a change only: `library set-uploads` run
  twice with the same value writes one entry, where it wrote two.
  The folder must be writable for an opened library to receive anything: in
  Docker, mount it without `:ro`, which the compose file now says.
- **Tracks are picked in a folder and acted on together.** A checkbox leads
  each row of a filed folder and of To sort, Shift takes the range from the
  last one picked, and **Select all** takes what is loaded. The picked tracks
  are played, queued, moved to a folder in one write, or added to a
  playlist, new or existing; dragging a picked row takes the others with
  it. Filing a folder full of tracks took one menu per track.
- **The web client inside Home Assistant** (RFC-030). The Home Assistant app
  can show the player in Home Assistant's sidebar, through its ingress:
  `WAVEFLOW_INGRESS_BIND` opens a second listener that only the Supervisor
  may reach (`WAVEFLOW_INGRESS_PEERS`), and the client, its cookies and the
  origin check follow the prefix Home Assistant serves it under. Port 4533
  never reads that prefix. Sign-in is WaveFlow's own; offline listening,
  linking Last.fm and, with no `WAVEFLOW_PUBLIC_URL`, making a share are not
  offered in the panel, which says why.
- **A clip plays in the immersive view and from a track's menu** (RFC-029).
  The immersive view shows the clip in the cover's place, larger, and a clip
  opened in the detail view carries on there where it stood. **Watch the
  clip** in a track's menu, offered only for a track that has one, opens it
  in a dialog of its own without changing the queue: the track playing
  pauses, and resumes where it was once the clip closes.
- **Signing in through an OpenID Connect provider** (RFC-031). With
  `WAVEFLOW_OIDC_ISSUER`, `WAVEFLOW_OIDC_CLIENT_ID` and
  `WAVEFLOW_OIDC_CLIENT_SECRET`, the sign-in page offers the provider beside
  the password, and the desktop app gets it through the server's pages. An
  account is linked to its issuer and `sub`, never to a name; the first sign-in
  creates it unless `WAVEFLOW_OIDC_AUTO_CREATE=false`.
  `WAVEFLOW_OIDC_ALLOWED_GROUPS` and `WAVEFLOW_OIDC_ADMIN_GROUP` act at each
  sign-in. An existing account is linked by its owner from Settings, by an
  administrator's invitation, or by its `sub`, in the web client or with
  `account oidc-invite`, `link-oidc` and `unlink-oidc`. Each session records
  how it began (`password`, `oidc`, `delegated`, or `legacy` before this
  release).
- **The provider as the only way in.** `WAVEFLOW_OIDC_ONLY=true` refuses every
  password, makes the first administrator through the provider with the setup
  token, and asks a session the provider opened of everything that opens a new
  way in: pairing a device, issuing an API token, setting a Subsonic password,
  creating an account, linking. Each boot revokes the sessions and unredeemed
  consent codes the provider did not open. API tokens and Subsonic passwords
  survive.
- **The Subsonic API can be turned off**: `WAVEFLOW_SUBSONIC_ENABLED=false`
  unmounts `/rest`, and no Subsonic password is read or set
  (`409 subsonic_disabled`).
- **An administrator deletes an account from the web.** Each account in
  Administration ends with *Delete account* and a confirmation that says what
  goes with it; not offered for the account signed in. The route existed with
  no caller: it now refuses the owner of a library with `409`, where the
  schema's `ON DELETE RESTRICT` surfaced as an error nobody could read, and
  records `account.deleted` with the username.

### Fixed

- **A sync socket ends with the credential that opened it** (#478). It was
  authenticated once, at the upgrade, and stayed open after its session was
  signed out, its API token revoked or its account disabled or deleted. It
  asks again at every heartbeat and before every notice, and closes with
  `1008`; a refresh does not close it.
- **An encrypted ID token is named in the log.** With an encryption key set on
  the provider, every sign-in failed with "the ID token cannot be read"; a JWE
  is now logged as such, with the fix.
- **The web client refuses a return address that holds a control
  character**, which the URL parser could have read as another host.
- **A clip no longer plays on behind the immersive view.** The detail view
  stays mounted under it, and a clip opened there went on sounding, out of
  sight, once the immersive view opened.
- **Leaving a clip open no longer leaves the track paused.** Going to
  another page with the clip open on the playing screen, or pressing Back
  behind a track's clip, gives the track back as closing the clip does.

- **A library registered or deleted from Administration shows at once.** The
  library picker and the catalogue read a list taken at sign-in, so a new
  library appeared only after a reload.
- **Scrobbling asks for each destination's secret by its own name.**
  ListenBrainz calls it a user token, and says where to find it; Maloja
  keeps the API key. A destination the operator declared but the account
  has not linked yet says so, where "Not linked." read as a configuration
  that had not been taken; and a Last.fm destination with no application
  names the two variables it needs, which the metadata key does not
  replace.
- **The Transcoding and Updates panels of Administration no longer touch.**
- **A folder lists its tracks album by album.** It sorted by each track's
  own artist, so a compilation, or an album with a guest on one song, came
  apart among the other albums. It now sorts by the album's artist, the
  album, then disc and track.
- **A browser on the wrong address is told so.** With `WAVEFLOW_PUBLIC_URL`
  set, signing in from any other address answered "Wrong username or
  password." and the setup screen "Setup failed", although both were right.
  The server now refuses such a request with its own code,
  `403 origin_rejected`, and both screens name the address the page is on
  and the setting to correct. A missing or malformed `Origin` keeps
  `forbidden`.

### Changed

- **The compose files pass the optional settings on from `.env`.** A
  variable written in the `.env` beside a compose file reached the server
  only if the file named it under `environment`, and neither named any
  optional one: the metadata providers, lyrics, podcasts, Maloja and the
  Last.fm application stayed off however they were written. Both files now
  name them, and `WAVEFLOW_UID` and `WAVEFLOW_GID`, empty meaning the
  default; a variable they do not name still has to be added by hand.
- **`WAVEFLOW_MUSIC_PATH` is required by both compose files.** Unset, they
  mounted `./music`, which Docker refuses to start on when it does not
  exist; Compose now stops before starting anything, and says which line
  to write in `.env`.
- **The README installs with Docker Compose step by step**, from an empty
  folder, with every command in its `docker compose exec` form, the steps
  that follow the first start in the web player rather than a terminal, and
  a table of what goes wrong and why. The operations guide gains *Switching
  scrobbling on*, which separates scrobbling's variables from the metadata
  key.
- **waveflow-core is pinned to its `v2.4.0` tag**, from `v2.2.0`. Its clip
  rule changes, and the scan's copy of it follows: on a case-sensitive disk
  holding two spellings of a track's name in one extension (`Song.webm` and
  `song.webm` beside `song.flac`), the video spelt like the track is linked,
  where the first by name (`Song.webm`) was. A library rescans nothing for
  it; the link moves at the next scan of that folder.
- **argon2 0.6 and notify 9.** A password is hashed with the same
  parameters, and a hash written before verifies as it did, which a test now
  holds with one written by argon2 0.5. reqwest stays on 0.12, the version
  waveflow-core links, so the binary keeps one HTTP client.

## [2.3.0] — 2026-11-17

The schema gains one table, `track_clip`, so going back to 2.2.2 takes a
restore. A scan drops the tracks that were really a song's music video (see
*Fixed*).

**A response grows one field.** Every native track (`SongItem`, and through
it `TrackDetail`, the listings and the catalogue snapshot) carries `clip`:
`{ "format", "byte_size" }` or `null`. The Subsonic façade is untouched.

### Added

- **A track's music video** ([RFC-029](docs/rfcs/RFC-029-track-music-video.md)).
  The clip is the video named like the track, case ignored, beside it or in
  a `Clips` folder beside it, or the track's own `.mp4` when it holds a
  moving picture; several candidates are taken in the order `mp4`, `m4v`,
  `mov`, `webm`, `mkv`, each confirmed by its content. The rule is the
  desktop's, and a test holds the server's answer to
  `waveflow_core::scanner::clips::find_clip` over every case it
  distinguishes.
  - The scan records the link in a new table, `track_clip`, and drops it only
    where it could see the clip go, so a `Clips` folder that cannot be read
    keeps its links. A link that changes is the track's `upsert` on the
    change feed.
  - `GET /api/v2/tracks/{id}/clip`, `POST /api/v2/tracks/{id}/clip-ticket` and
    `GET /api/v2/clip-stream/{ticket}` serve the file as it is, whole or by
    range, never transcoded, to whoever may play the track, re-checked at
    every request. The ticket is a fourth kind, `0x04`, which opens neither
    the audio nor a canvas, nor is opened by theirs; no ticket minted before
    the upgrade stops working. Its path is redacted from traces as the other
    tickets' are.
  - The web client plays it. On the playing screen, **Watch the clip** shows
    the video in place of the cover, with its own sound: the track pauses,
    and takes over at the clip's position when the clip closes or ends,
    playing on if it was playing. A ticket that expires while the clip is
    paused is renewed once, at the same position.

### Fixed

- **A music video beside its song is no longer a second track**
  ([RFC-029](docs/rfcs/RFC-029-track-music-video.md) decision 4). `mp4` is
  an audio extension, rightly, so a video named like its song,
  `Album/Song.mp4` beside `Album/Song.flac` or in `Album/Clips/`, was indexed
  as a track whose audio was the clip's soundtrack. The scan now leaves it
  out, by the rule the desktop applies. An `.mp4` is left out only when a song
  of its name sits beside it and the file really holds a moving picture: an
  audio `.mp4` always stays a track, and so does a video with no song of its
  name. A change in a `Clips` folder now scans the folder above it, where
  the song is.

  **On a server that already indexed such a video**, the next scan finds that
  track gone, as it would a deleted file: it becomes unavailable, then is
  purged under the library's rules, and whatever a member had on it goes
  with it: a favourite, a rating, plays, a playlist entry. It was never a
  track; it was the clip of one, played without its picture.

- **A cover stored as `.bin` is served again.** Before waveflow-core v2.1.0,
  a WebP cover whose tag declared no MIME type lofty knows — what a video
  thumbnail usually is — was stored as `<hash>.bin` under a row saying
  `bin`, and no route could serve it: the album showed no cover. Neither the
  new core nor a full rescan changed that, since an existing row is never
  rewritten. At every boot, before the first sweep of the store, the server
  now reads each cover still stored as `bin`, and one whose bytes are a JPEG,
  a PNG or a WebP is renamed to match and its row follows. Every copy is
  judged by its hash, so a damaged one never replaces or outlives a whole
  one; a `bin` that is none of the three formats, or of which no copy is
  whole, is left as it is. The sweep of the store now recognises
  `<hash>.bin`: the cover while its row says `bin`, and a leftover it
  collects once the row names a whole typed copy. The pass finds nothing to
  do once it has run, and the desktop makes the same repair at its scan.

- **A GIF or BMP cover is served.** The scan takes a `cover.gif` or a
  `cover.bmp` as an album's folder cover, and stores an embedded picture
  declared `image/gif` or `image/bmp` under that format, but the routes knew
  only JPEG, PNG and WebP: such an album had a cover and showed none, natively,
  through the Subsonic façade and on a share page alike. Both are now served
  with their own content type, a GIF as it is, animated if it is. The sweep of
  the store recognises the two names with them, so an unreferenced one is
  collected rather than reported as unknown every day. TIFF, which the scan
  also stores, is still not served: almost no browser or client decodes it.

### Changed

- **waveflow-core is pinned to its `v2.2.0` tag**, from `v2.0.0`, through
  `v2.1.0`. Two things `v2.1.0` changes in a scan, for a file read from now
  on:
  - an empty picture is passed over in the fallback too: a file with no
    front cover whose first picture holds no bytes now takes the next
    picture, where it used to have no cover at all;
  - a cover's format is read from its bytes (JPEG, PNG, WebP) before the
    MIME type its tag declares, so a WebP thumbnail declared `image/jpeg`,
    or not declared at all, is stored as `.webp` where it was stored as
    `.jpg` or as `.bin`, the latter never served. A cover already in the
    catalogue as `.jpg` keeps that format, even through
    `database rescan-full`: the row is addressed by the content's hash and
    is not rewritten, and the cover is served, typed as a JPEG. One stored as
    `.bin` is repaired at boot (see *Fixed*).

  The rest of `v2.1.0` is the desktop's or is not called by the server: the
  artist identity by MusicBrainz id, the tag workshop, and `scanner::clips`,
  which RFC-029 uses.

  `v2.2.0` changes nothing the server reads. Its repair of ID3 tags written
  in a legacy East Asian code page (`scanner::legacy_text`, which turns `Ò¹Çú`
  back into 夜曲) sits inside the core's own tag reader, and the server's scan
  reads tags through lofty directly. The text decoder gains
  `text_encoding::guess`, the step its `decode` always took, and an imported
  playlist now names its encoding from it, where the server kept a copy of
  that step. `canonical_name`, the audio extensions, the decoded text and
  lofty are unchanged, so no derived identifier moves.

## [2.2.2] — 2026-11-13

No response changes shape and the schema is 2.2.1's. The Subsonic façade
changes in one way only: a range answer may be longer (see below).

### Fixed

- **The image starts on a data directory it did not create** (#444, #445). It used
  to start as its account (uid 4533), and in a folder the host provides,
  Home Assistant's above all, it stopped on *unable to open database file*.
  It now starts as root, gives the data directory to that account and runs
  the server as it, not as root unless `WAVEFLOW_UID=0` asks for it;
  `docker exec … waveflow-server` steps down
  the same way. `WAVEFLOW_UID` and `WAVEFLOW_GID` name another account, and
  `--user` still runs the server as the account given, without the hand-over.
  The group is now 4533 too, where it was whatever number Debian drew: the
  first start changes the group of an existing data directory, once. The
  hand-over gives the account nothing that was not the data directory's: a
  mount inside it, a hard link, and the target of a symbolic link keep their
  owner, and a data directory set to `/`, reached through a link or under a
  folder that is not root's alone is not handed over at all.
- **A range read runs to the end of the span asked for** (#444, #446). An open
  range, `bytes=N-`, stopped 8 MiB after its start, on the native stream and
  on the Subsonic façade alike. HTTP allows it and `Content-Range` said so,
  but the desktop app took the end of that 206 for the end of the file: a
  track it streamed from the server stopped about a minute in, sooner for a
  high-resolution FLAC. The cap dated from when a range was read into memory
  whole, and has guarded nothing since the body is streamed. A client that
  already asked again from where the answer stopped sees fewer requests and
  nothing else.

## [2.2.1] — 2026-11-10

No response changes shape, the Subsonic façade is untouched and the schema is
2.2.0's.

### Changed

- **waveflow-core is pinned to its `v2.0.0` tag** (#442), instead of the bare
  revision `102df003`. Two things it changes in a scan, for a file read from
  now on:
  - the cover taken from a file's tag is its front cover, not its first
    picture, so a back cover or a booklet page stored ahead of the front no
    longer becomes the track's and the album's cover. A file already in the
    catalogue keeps its cover until the
    file changes, or until `waveflow-server database rescan-full` has every
    file read again;
  - a cover goes to the artwork folder through a partial file and a `rename`,
    so a write cut short by a crash or a full disk no longer leaves a
    truncated image under the name later scans reuse.

  The core now also lists WavPack (`wv`) and Monkey's Audio (`ape`). The
  server leaves them out of the scan and of uploads, as before: the FFmpeg its
  images and archives ship decodes neither. The standalone packaging accepts
  a core pinned by tag, and `SOURCE.txt` still names the commit.
- **Dependencies.** Every Rust dependency at its latest compatible version
  (#438, #442); the web client on vite 8.3.7, `@vitejs/plugin-react` 6.3.0 and
  the patch and minor updates of #439 and #440; the workflow actions of #441.
  The web client is built with bun 1.4.4, pinned in the workflows, the
  `Dockerfile` and the GitLab pipeline instead of following `latest` or `1`.

## [2.2.0] — 2026-11-07

### API

- **`GET` and `PUT /api/v2/server/update`** (#435, RFC-028), administrators
  only, as the other administrative routes: `401` without a credential, `403`
  for an account or a token without administrative authority. The `GET`
  reports the update check: its policy, an administrator's stored answer, the
  running version and its channel, the manifest last read, whether it names a
  newer version, when the check last ran and why it last failed. The `PUT`
  records an administrator's answer and is `409` when the environment decided.
  Nothing else changes shape, and the Subsonic façade is untouched.

### Added

- **The update check** (#435, RFC-028). `WAVEFLOW_UPDATE_CHECK` is `ask` by
  default: nothing is sent until an administrator agrees, and the answer is
  kept in a new `instance_update_check` table. Once on, the server reads its
  channel's manifest on `download.waveflow.app` five seconds after boot, then
  daily and at once when it is turned on, through the outbound client every
  request uses, under the 2 MiB ceiling, the whole request bounded by its
  timeout. A pre-release follows `beta.json`, which every release moves; any
  other version `stable.json`. A manifest is refused unless coherent — a
  Semantic Version, its tag, no pre-release on stable, and a page and notes
  that are `http(s)` addresses — and a failure is kept as a one-word verdict.
  `WAVEFLOW_UPDATE_URL` names another folder (`https`, or `http` on loopback).
  The web client asks the first administrator, then announces a newer version
  with its page and how to update, dismissable per version; Settings ›
  Administration holds the switch.
- **Releases keep a second home** (#434). `release.yml`'s `mirror` job copies
  the archives, the FFmpeg sources, `SHA256SUMS` and the release page to the
  R2 bucket behind `download.waveflow.app`, under `server/releases/<tag>/`,
  reads every file back through the public address against `SHA256SUMS`, and
  writes the channel manifests the update check reads, which never move
  backwards. `mirror-gitlab.yml` pushes `main` and the tags to a GitLab
  backup, and `.gitlab-ci.yml` is a standby twin of the workflows, off until a
  switch; the release logic both run is in `scripts/release/`. The archives of
  2.1.0-rc.1 to 2.1.2 were copied by hand.

### Changed

- **The `Dockerfile` accepts an optional `gitconfig` build secret**, which
  the GitLab pipeline uses to fetch `waveflow-core` from its backup; a build
  without it is unchanged.

## [2.1.2] — 2026-11-06

### Security

- **The chapter guard follows lofty out of a `LIST INFO` it stops reading
  partway** (#431). lofty reads the items of a WAV's `LIST INFO` as chunks of
  their own, and when it stops among them — at a name that is no FourCC, at an
  item longer than the list, or behind an item that runs past its end — it
  goes on with the file's chunks from there rather than from the end of the
  list. A chunk header standing there could send lofty anywhere in the file,
  deep into the audio, onto a tag chunk the guard never reached, since the
  guard went on from the end of the list: a crafted WAV carried nested chapter
  frames past it to lofty, the crash 2.1.1 guards against. 2.1.1 is affected:
  measured on its tag with nine files built for the purpose, the server's own
  call to lofty read the tag in all nine and the guard passed the hostile twin
  of six — the three names that are no FourCC, the item longer than the list,
  the item running past it, and the odd item behind a zero. What was measured
  is the tag reaching lofty's ID3v2 parser, through the call every tag chunk
  goes through; no process was crashed along this path. The guard now works
  out the places lofty goes on from after a `LIST INFO` and walks on from
  each, and tests hold the three ways lofty stops, both continuations of an
  odd item, and the padding of an odd list, against lofty itself. It also
  walks the items of every `LIST`, whether or not the list fits the file:
  lofty keeps its count of what is left of the file apart from where it reads,
  each list whose last item runs past its end leaves that count eight bytes
  ahead, and after enough of them lofty takes a last `LIST INFO` longer than
  the file and reads the tag its items lead to. That way past the guard never
  shipped — 2.1.1 refuses those files, measured on its tag; it was found in
  review of #431, in the walk that pull request first proposed. A seeded sweep
  of 100,000 malformed WAV and 100,000 malformed AIFF layouts now runs with
  the tests. Each layout is built twice around one tag chunk: lofty reads the
  twin whose tag it refuses with an error of its own, which shows it handed
  that chunk to its ID3v2 parser, and the guard's chunk walk (`check_chunks`,
  not the scan of the file's head) reads the twin that nests chapter frames.
  No layout whose tag lofty parses may pass the walk.

### Fixed

- **The chapter guard no longer refuses a large WAV, AIFF or FLAC that nests
  nothing, in the shapes a conforming writer produces** (#428, the known issue
  2.1.1 shipped). The guard gave up on a file once it had read 64 MiB of it,
  and two honest shapes reached that budget: a WAV or an AIFF with a chunk of
  odd length ahead of its audio, where the walk read the audio's header one
  byte off and, whenever the size it misread landed inside the file — which
  depends on the size of the audio, not on how large the file is — read the
  audio itself as a chunk; and a file that opens on neither but carries
  `RIFF` or `FORM` further in, such as a FLAC that keeps the chunks of the WAV
  it was made from (`flac --keep-foreign-metadata`), where the walk left the
  embedded structure and read the audio as chunk headers. The guard now walks
  a WAV or AIFF only when `RIFF`/`FORM` opens the file and carries the
  matching form type, the only shape lofty reads as chunks. Within that walk
  it stops where lofty stops: at a chunk name that is no FourCC, which is how
  the audio's header looks when read one byte early from a zero padding byte,
  and at a chunk declaring more than the file holds, from which lofty reads no
  tag. And it reads no chunk body but a tag's, since lofty skips every other
  body with one seek to its end: behind a padding byte that is missing or
  written as a letter, where the walk goes on inside the audio — as lofty does
  in the second case — it steps from header to header there without reading
  the audio. Tests hold each of those behaviours of lofty, so a change in
  lofty fails them. A tag nested behind an odd chunk, or behind the audio that
  follows one, is still reached and refused, whatever stands where the padding
  byte goes, because both continuations are still walked. A refusal for an
  exhausted budget, or for a read that fails partway through the file, is now
  told apart from a nesting and no longer claims the file nests chapter
  frames. On a full rescan a file the guard refuses marks its track
  unavailable rather than deleting it; the file is untouched and a later scan
  that reads it restores the track. #430 left a residue behind a padding byte
  that is missing or a letter, a few files in a thousand of those refused for
  the budget; #431 closes it by reading no body lofty skips. Measured on built
  files with pseudo-random audio of 100 MiB to 3.5 GiB, 1,600 sizes for each
  padding: none refused.
- **The chapter guard refuses a file it fails to read partway** (#429). It
  took any read error for the end of a clean file and passed the file, while
  the parser that runs next reads on and could still meet chapter frames the
  guard never reached. A read that fails partway now refuses the file — not
  indexed by a scan, an upload answered `422` — where 2.1.1 passed it; a read
  that is merely interrupted is retried, as the parsers retry it, rather than
  refusing a benign file. #430 closes the reads #429 left out in the walk of
  a WAV or AIFF: the seek to the file's end that measures it, and the header
  and the body of a chunk, whose failure still skipped the check of the tags
  behind it.
- **The chapter guard refuses a DSD file whose header it fails to read**
  (#433). The refusal of a failed read (#429) covered the scan of a file's
  head and the read of a tag once located, but not the short reads that locate
  the tag of a `DSF` or `DFF` file: the four bytes naming the container, the
  offset a `DSF` gives its tag, the length and the chunk headers of a `DFF`. A
  failure of one of those still passed the file, as in 2.1.1, and the DSD
  reader's own read of the same bytes could then succeed and hand the tag to
  the `id3` crate unchecked. They are now refused like any other failed read,
  and so is a reader that cannot tell where it stands. A file that merely ends
  before such a header still passes, since the DSD reader meets the same end,
  and an interrupted read is retried. Read from the code in review of the
  2.1.2 release, raised by CodeRabbit on #432; outside the tests, no file was
  made to fail a read on demand.

### Known issues

- **A file that changes between the guard and the reader is not covered.**
  The guard reads a file, then lofty or the DSD reader opens it again by its
  path. A file that grows or is rewritten between the two, such as one still
  being copied into a scanned folder, is parsed as it then is, not as the
  guard saw it. Where the guard met the end of the file ahead of a tag — fewer
  than ten bytes where a DSF says its tag stands, for one — it passed a file
  with no tag there, and the reader may find one. This has been so since
  2.1.1: the guard and the reader each open the file and read it at their own
  moment, so a change between the two cannot be ruled out. It takes write access
  to the library folder and a change that lands between the two reads. An
  upload opens no such window by itself, being received whole, hashed and
  moved into place before it is read, but nothing keeps a file from being
  changed in the folder afterwards, by someone who can write there.
  Once the file is whole, every later read of it meets the guard again, the
  scan at the next start included. Read from the code, not measured.

## [2.1.1] — 2026-11-05

### Security

- **A file whose ID3v2 chapter frames nest no longer crashes the server**
  (#426). A `CHAP` or `CTOC` frame can hold frames of its own, and the tag
  readers the server uses, lofty and the `id3` crate, recurse once per nested
  level with no limit, so a crafted tag of a few kilobytes overflowed the stack
  and aborted the whole process. An upload put the file in the library before
  reading it, and a file in a scanned folder was read by the next scan, so the
  scan at start-up met it again and the server crashed on every restart until
  someone removed the file by hand. A check now runs ahead of both readers, for
  every format and for the ID3 tag inside a DSF or DFF file, and refuses a tag
  whose chapter frames nest more than three levels under the first, well short
  of the depth that overflows the stack; one chapter frame inside another is
  not refused. An upload of a refused file is answered `422` and the file is
  taken back out of the library; should the disk allow neither moving it back
  nor deleting it, the answer is `503` and the file and its session stay. A
  scan records an error for the file and goes on. A real chapter layout, with
  a table of contents, titled chapters, links and pictures, is read as before.
  Every version from 2.0.0 to 2.1.0 is affected.

### Known issues

- **The check refuses some large files that nest nothing** (#428). It gives up
  on a file once it has read 64 MiB of it, and two shapes make it read that
  much with no chapter frame in them: a WAV or an AIFF with a chunk of odd
  length ahead of its audio, and a file that is neither with the letters
  `RIFF` or `FORM` in its first 64 KiB, such as a FLAC that keeps the chunks
  of the WAV it was made from. Measured on files built for the purpose:
  refused at 70 MiB, read at 10 MiB. The file is not indexed, or its upload is
  answered `422`, for a reason that speaks of nested chapter frames; the file
  itself is never changed.

## [2.1.0] — 2026-11-03

### Added

- **The web client in seven more languages**: German, Spanish, Italian,
  Japanese, Korean, and Simplified and Traditional Chinese, beside English and
  French. Settings › Language offers each, and a browser set to one opens in
  it. A Chinese browser gets the script its reader uses: Traditional for
  Taiwan, Hong Kong and Macao, Simplified elsewhere. Native speakers reviewed
  all seven.
- **`waveflow-server health`**, which asks `/ready` at `WAVEFLOW_BIND` and
  exits 0 on its readiness answer, or prints one line and exits 1. The Docker
  image's `HEALTHCHECK` now runs it, and curl, installed for that check alone,
  has left the image.
- **Laptop mode opens the browser** on start, and a second copy opens it on
  the one already running (#397). On a first start on Windows and macOS,
  unless it listens on a wildcard address, it lands on the sign-in screen with
  the setup token filled in, handed over in the URL fragment so it reaches no
  request and none of the server's logs.
  `WAVEFLOW_LAPTOP_OPEN_BROWSER=false` turns it off; an installed server never
  opens one.
- **A minimal LGPL FFmpeg, built in CI** by `packaging/ffmpeg/build.sh` for
  Windows, macOS (arm64 and x86_64) and Linux (x86_64 and arm64), from pinned
  and checksummed tarballs, with only the components the server uses and no
  protocol but `file` and `pipe`; each build passes the `media`, `quality` and
  `canvas` tests before it is uploaded. The standalone archives ship it; the
  image keeps Debian's FFmpeg for now.
- **Standalone archives on every release** (#399), to run the server on one
  computer without Docker: `waveflow-server-<version>-windows-x86_64.zip`,
  `-macos-arm64.zip`, `-macos-x86_64.zip`, `-linux-x86_64.tar.gz` and
  `-linux-arm64.tar.gz`, each one folder holding the server, its own FFmpeg,
  `laptop.env`, the licences and a `README.txt`, with
  `ffmpeg-<version>-sources.tar.gz` and a `SHA256SUMS` over all of them. Windows
  and macOS warn on the first launch, and the `README.txt` says what to click
  past. The Linux server is static against musl and runs on any distribution;
  the Windows one needs no Visual C++ redistributable. Each archive is started
  and made to play a file on its own platform before the release attaches it,
  and the image's tags wait for them too, so a tag whose archives fail publishes
  neither.
- **The standalone executables are signed** (#401), as the desktop app's builds
  are: with a self-signed Authenticode certificate on Windows, ad hoc on macOS.
  A file changed after signing no longer matches its signature, but neither
  system trusts these signatures, so the warnings of the first launch stay. A
  release needs the `SIGNTOOL_PFX_BASE64` and `SIGNTOOL_PFX_PASSWORD` secrets:
  without them the archives stop before they build and nothing is published,
  though the image's build still runs.
- **Transcoding profiles** (#403, [RFC-027](docs/rfcs/RFC-027-transcoding-profiles.md)):
  an account can say once what an app that does not ask should get, as a default
  and per Subsonic client name, in Settings › Playback or through
  `/api/v2/transcoding-profiles`. A request naming a format or a bit rate is
  answered as before, and so is every request of an account with no profile.
  Under one, a Subsonic `stream` or a native stream that names neither may now be
  transcoded, a source at or under the bit rate excepted. Stream tickets, and so
  the web player, downloads and public shares keep the original. An app that seeks
  by byte range may fail to seek in a transcode still being encoded; a row of
  Original for it puts it right.
- **The transcoding state in the web client's administration**: whether the
  server can transcode (without it, listeners get the original files only),
  the transcodes running against the global limit, the per-account limit and
  the output formats, read from `GET /api/v2/transcode/status` and asked again
  every ten seconds while the screen is open.
- **The web client follows the library event stream** (#405): an open tab
  shows what a scan, an upload from another device or a tag correction changed
  without a reload. `GET /api/v2/libraries` answers a new field for it,
  `events_cursor`, the head of each library's change feed — where a client that
  has just read the catalogue starts following, which the feed alone cannot
  say once retention has trimmed it.

### Changed

- **The image runs on Debian 13 (trixie)** instead of Debian 12, and its FFmpeg
  goes from 5.1 to 7.1 (#395). **Its first boot measures every lossless file
  again**: a quality measurement is current only for the FFmpeg that took it
  (RFC-016), so the boot deletes every row of `track_quality` and the
  background analysis takes each lossless file anew, one at a time by default
  and never while a scan runs. On a large library that is hours of one core,
  and each file reads `pending` until its turn comes.
  `WAVEFLOW_QUALITY_PARALLELISM` paces it: raise it to finish sooner on a
  machine with cores to spare, or set it to `0` to hold the analysis off until
  a quieter moment.

## [2.0.1] — 2026-10-30

### Added

- **A compose file that puts the server behind Caddy**, in `packaging/caddy/`.
  Caddy terminates TLS with an ACME certificate for a public name (Let's
  Encrypt, or ZeroSSL as its fallback), or one from its local authority for a
  `.internal` or `.home.arpa` name or an IP address. The server publishes no
  port, and the trusted proxy is already set.
  The operations guide explains both certificates, why an untrusted one stops
  offline listening and Android clients, and gives the nginx equivalent.

### Fixed

- **A server that never asked for Last.fm no longer warns about it at every
  boot.** The default Last.fm instance every server declares, with no
  application registered, is Last.fm switched off, which the destinations
  listing already reports as `no_application_configured`. The warning is kept
  for a Last.fm instance the operator named with `WAVEFLOW_SCROBBLE_LASTFM_URL`.

## [2.0.0] — 2026-10-29

The first stable release: 331 commits since `2.0.0-beta.1`.

### Changed — response shapes

- **`getPlayQueue` with nothing saved sends no element at all** (#259), the
  empty `<subsonic-response>` the reference documents. This closes the deviation
  `2.0.0-beta.1` listed under its known issues: the bare `playQueue` it sent had
  no valid form.
- **`PlaylistImport.encoding` is an open set** (#296): the encoding's WHATWG
  name in lower case (`utf-16le`, `shift_jis`, `gbk`, …) where it was
  `utf-8` or `windows-1252`. The two old values are spelled as before.
- **A write on a removed track or an emptied album is refused as not found**
  (#370, #377): 70 on the façade, 404 on `/api/v2`, and nothing is written or
  deleted. A replay under the operation id of a write that succeeded before
  the files went answers as that write did. `savePlayQueue` is the exception:
  it saves the queue without the tracks that went. An album whose files have
  all gone leaves every catalogue listing and search, native or Subsonic; the
  account's favourites and ratings keep its id.
- **Legacy Subsonic clients get the Subsonic answer** (#374, #375).
  `WAVEFLOW_SUBSONIC_LEGACY_CLIENTS` (`DSub` by default) names clients that
  receive no OpenSubsonic fields and XML as `text/xml`, errors included. Every
  other client receives what it did before.
- **Smaller Subsonic corrections**, most found by the third client campaign: an
  unsynced lyrics line is an object with a `value` in JSON (#367); `getIndexes`
  lists tracks with no album as root `child` elements (#372); `getShares` gives
  the owner each share's `url`, and `createShare` accepts an album and shares
  its tracks (#373); `getTopSongs` answers from this account's listening
  history instead of an empty container (#252).

### Added

- **Metadata enrichment, opt-in** (#271–#276) — Last.fm biographies and similar
  artists, and Deezer portraits, behind `WAVEFLOW_METADATA_PROVIDERS`, off by
  default. `getArtistInfo`, `getSimilarSongs` and the artist page read them.
- **Artist imagery** — a portrait and a banner chosen by hand or from a Deezer
  search (#309–#311), and an automatic banner from TheAudioDB's fanart (#314).
- **Splitting joined artist credits** by decision, and a "Needs attention" page
  (#316).
- **The real quality of a file**, measured from its audio in the background,
  with a Quality page and a spectrogram (#319, #320).
- **The library browser** — a track's Properties and download from its menu,
  uploaded `.lrc`, `.txt` and `.ttml` lyrics, and folders of the library's own
  to file tracks into (#298–#306).
- **Libraries and scanning** — an incremental scan that opens only what changed
  and survives an unreadable folder (#324); built-in exclusions and
  `.waveflowignore`, symbolic links, missing tracks and their purge, renaming,
  moving and deleting a library, and a filesystem watcher (#328, #335).
- **Playlists and shares** — a track can repeat in a playlist, public playlists
  are readable by other accounts, and a share link opens a player page (#327,
  #335).
- **Playback** — ReplayGain in the web player, discography by release type and
  "Appears on", an installable web client, and AAC transcoding (#326, #335).
- **Smart playlists, podcasts and internet radio** (#258, #333, #338, #342):
  podcasts behind `WAVEFLOW_PODCASTS`, off by default; stations and episodes
  play through the play bar, with their artwork.
- **Discovery** — lyrics from LRCLIB (opt-in), listening statistics, mixes, and
  similar songs drawn from the catalogue when no provider is set (#334).
- **`.m3u` playlists** imported and exported, with a report of the entries that
  did not resolve (#253).
- **Recovery from a lost or compromised instance key** — `key rotate` and
  `key adopt` (#261).
- **Security** — sign-in throttled against guessing (#323); a one-time token
  guarding first-run setup, security headers on the web client and on shares,
  and a copy of the database and key before every migration (#325); bounded
  reads from other hosts, FFmpeg restricted to local files, `/reference` served
  from the binary, and a disabled account's shares and tickets closed (#332).
- **Compression** of what the server sends (#243).
- **The web client** grew a Songs page with search as you type (#244), a
  file's technical fields and quality meter (#246), a Settings hub with the
  account's own clients and Subsonic credential (#247, #249, #337), a
  Maintenance hub (#340), lyrics and immersive views (#250), an artist's most
  played (#252), links to each credited artist (#341), and a redesign across
  every theme (#289, #318, #347–#349).
- **The image on Docker Hub** as well as GHCR, same tags and digest (#313).
- **Running outside Docker** — `ffmpeg` and `ffprobe` found beside the
  executable before `PATH` (#380), and laptop mode: a `laptop.env` beside the
  executable, `WAVEFLOW_LAPTOP` moving the data folder to the system's
  application-data folder and the cache to 2 GiB, and a second copy on the same
  port handing over instead of starting (#383, #385). The standalone archives
  that will carry them are not published yet.
- **The source of the running version offered to its users** (#384), as
  AGPL-3.0 §13 asks: a link under the sign-in form and in Settings, `source` in
  `/health`, and the licence's URL in the OpenAPI document.

### Changed

- **`.lrc`, `.txt` and `.m3u` files in other encodings are read** through
  `waveflow-core`'s decoder (#296): GB18030, Big5, Shift_JIS, EUC-KR, UTF-16 and
  the Windows code pages, where non-UTF-8 sidecars were dropped and playlists
  fell back to Windows-1252.
- **The image no longer compiles libopus**, and `cmake` is gone from it (#285).

### Fixed

- **A seek probed by a bounded range is answered from its own encode** (#368):
  a `206` with a length, where iOS players got a live stream they could not
  probe.
- **Search no longer finds an album by the title of a removed track** (#371).
- **A write no longer answers 503 while another connection still holds the
  lock** (#331), and a cold boot gets longer than five seconds to open its
  database (#240).
- **A genre named twice no longer fails a whole scan batch** (#358), with the
  other defects the restructuring reviews found.
- **A track listed twice in a playlist keeps two rows**, each with its own
  rating (#279).
- **rustls 0.23.46**, for GHSA-c8m5-c952-6cm4, GHSA-w44r-93j7-qv28,
  GHSA-h2v8-394m-p7vv and GHSA-vp88-798v-h67f. rustls only carries the
  server's outbound requests, through reqwest; the server terminates no TLS.

### Verified for this release

- **The OpenSubsonic façade, replayed on 2026-10-27 and 2026-10-28** against
  **Juliet 8** on a physical iPhone, **Feishin 1.17.0** on Windows desktop, and
  **Symfonium 15.1.0** and **DSub 5.5.3** on an Android 17 emulator, with every
  result read back from server state. It found the defects fixed by #368 and
  #370–#375, and DSub was replayed against those fixes the same day. Juliet
  and DSub keep a `limit` for their own behaviour; see
  [the compatibility matrix](docs/compatibility/subsonic-compatibility.md).

## [2.0.0-beta.1] — 2026-09-16

361 commits since `2.0.0-beta.0`.

### Changed — response shapes

Three changes a client must follow — two on `/api/v2`, which the desktop app
consumes, and one on the Subsonic façade.

- **`GET /api/v2/scrobble-destinations`** — the `unavailable` field now carries
  a **case**, not an English sentence: `no_application_configured` or
  `browser_journey_needs_https`. It was printed verbatim into a client that
  ships in two languages, which told a French reader in English what to change
  in their configuration. The wording now belongs to whoever is doing the
  telling.

- **`GET /api/v2/scans/{id}/events`** — the `progress` frame now speaks the same
  shape as `GET /api/v2/scans/{id}`, where it used to send a second shape of the
  same reading: `id`, `total_files` and `processed_files` instead of `scan_id`,
  `total` and `processed`. A watcher that bound `total_files` showed `undefined`
  from the first progress frame on. The type behind it is deliberately no longer
  serialisable, so the other shape cannot come back.

- **`getPlayQueue` and `getNowPlaying`** name their children **`entry`**, not
  `song`. The Subsonic schema renames a media item inside those two containers
  exactly as it does inside a playlist, and this server sent `song` in both
  until now. A client that decodes against the schema read an empty queue and an
  empty now-playing list; three client campaigns passed over it because every
  client that met it was lenient. `playQueue` also gains the **`username`** the
  schema requires beside `changed` and `changedBy`.

  Both names are deliberately **not** emitted together: a response carrying
  `entry` *and* `song` would conform to neither contract and would need a second
  wire change later to undo. The freeze on the Subsonic contract protects the
  clients that were validated against it, not a divergence from the
  specification — which is what a beta is for.

  `getPlayQueue` with nothing saved still answers a bare `playQueue`, unchanged
  and not schema-conforming. Making it so means omitting the element, which is a
  further wire change on the one call every client makes at startup; it is
  pinned by a test and left to decide after the beta, on #229.

### Added

- **External scrobbling.** ListenBrainz, Last.fm and Maloja, each a named
  instance whose URL is part of its identity. A listen leaves by a durable
  queue that survives a restart, is claimed before it is emitted, retries once,
  honours a standard `Retry-After`, and reports a health that cannot read
  `healthy` while three thousand listens wait. Last.fm authorises through a
  browser, and a machine with no browser on it has its own journey.
- **Canvas** — the looping visual a track can carry: its own store, six routes,
  a ticket, an event, and a sweep that collects what a failed upload left behind.
- **Uploads** — a library can be told to accept files; the server decides
  whether it wants one, receives it in chunks under a bounded session, and makes
  it a track.
- **Track corrections** — a track's tags, artists and genres can be corrected
  without rewriting the file. A correction leaves alone what it does not
  mention, and an empty patch writes nothing and announces nothing.
- **A library change feed** — `/api/v2` gained a change feed with a watermark a
  device acknowledges for itself, a retention trim, and an answer that says
  where the stream was cut.
- **Subsonic album output fields** — `originalReleaseDate`, `releaseDate`,
  `releaseTypes[]`, `recordLabels[]` and `discTitles[]` are answered where the
  tags carry them.
- **Search scoped to one library**, on both surfaces.
- **The web client** grew the screens it was missing: uploads, canvas placement,
  the track-tag editor, a live view of a running scan, API tokens, library
  membership, sort and filter on the browse pages, player modes, and the four
  gestures external scrobbling leaves to a client.

### Changed

- **The Subsonic façade is split by method family** rather than living in one
  module, and the domain services are split by domain. Seven defects introduced
  by the move were found and fixed before this release; the façade's observable
  behaviour is unchanged except where this file says otherwise.
- **A song is not a release** — a track no longer answers with fields that
  belong to the album it sits on.

### Fixed

Four of these were found by the client campaigns of 2026-09-16 and cleared
before the tag. All four shipped in `2.0.0-beta.0`; none is a regression this
release introduces.

- **A role separator no longer cuts inside parentheses** (#224). A `COMPOSER`
  reading `Kobee (Melange / INHOUSE), Holy M (Melange / INHOUSE)` names two
  people; the two slashes made three entities, each carrying a parenthesis it
  never opened, and they reached the catalogue as artists that search answered
  with. The reference's rule is untouched — `Bach/Gounod` is still two people
  and `AC/DC` is still one band.
- **`getPlayQueue` and `getNowPlaying` name their children `entry`** (#225), and
  `playQueue` carries `username`. See the response-shape section above: this one
  changes the wire.
- **A `416` no longer announces a length of zero** (#226). A transcode still
  being produced has no complete length, and `bytes */0` did not say "unknown" —
  it said the resource is empty, which a client may believe and never ask about
  again. The header is now omitted instead. A complete file, whose length *is*
  known, states it and answers `Accept-Ranges: bytes`, where it used to claim
  `none` and contradict every other answer for the same file.
- **A refusal that outlived its session neither renews nor replays** (#219). A
  sign-out and a sign-in fit inside one round trip, so a 401 raised for one
  account could arrive after another had signed in — renewing spent the new
  account's rotating refresh token for a request the old one made. Five routes
  did this, including the scan event stream.

- **The transcode a seek abandons is now cached**, and a cache fill has a
  deadline. A seek used to throw away the work it interrupted.
- **Artist favourites survive a change of artist identity spec.**
- **The track pid is a relocation hint**, asked only when path and content hash
  have nothing to say, and dropped wholesale when the track spec changes — a
  hint written under one spec must never be compared against a lookup computed
  under another.
- Numerous fixes across the scrobbling queue, the canvas store, the upload
  session, the event feed's tenancy, and the web client's session handling.

### Verified for this release

- **The upgrade from `2.0.0-beta.0`**: the tagged binary built a database from a
  real scan of 164 files, and the current binary opened it — **16 migrations,
  all successful**, schema 22 → 38, catalogue and FTS5 search intact. Nothing in
  the repository would have caught this: every integration target starts from an
  empty database. Tracked by #223.
- **The OpenSubsonic façade, replayed on 2026-09-16** against the whole
  replayed set — **Symfonium 15.0.1** and **DSub 5.5.3** on an Android 17
  emulator, **Juliet** on a physical iPhone, and **Feishin 1.15.1** on Windows
  desktop — with every result read back from server state rather than from what
  a client displayed. Playback and seeking on cold transcodes, catalogue
  browsing, the full playlist cycle, favourites, ratings, scrobbles and the
  server-side play queue all behave, and seeking by byte range was
  re-established on iOS and on desktop. Substreamer is not part of the set: that
  build no longer installs on the current Android device, and Juliet took its
  place. See [the compatibility matrix](docs/compatibility/subsonic-compatibility.md).

### Known issues

The four the client campaigns found were all present in `2.0.0-beta.0` as well,
and all four were fixed before this tag rather than carried into it: they are
listed above as #219, #224, #225 and #226.

One deviation is knowingly left in place: **`getPlayQueue` with nothing saved
answers a bare `playQueue`**, carrying none of the `username`, `changed` or
`changedBy` the schema requires. The schema has no way to say "empty queue" —
the reference omits the element — so conforming means removing it, which is a
further wire change on the one call every client makes at startup. No client has
been observed to mind. It is pinned by a contract test so it cannot drift
unnoticed, and #229 carries the decision.

## [2.0.0-beta.0] — 2026-08-23

First beta of WaveFlow Server v2: one axum binary, SQLite as the only database,
FFmpeg for transcoding, an OpenSubsonic façade, and a React client compiled into
the binary. The accepted design is
[RFC-002](docs/rfcs/RFC-002-waveflow-server-v2.md).

[Unreleased]: https://github.com/InstaZDLL/waveflow-server/compare/v2.6.0...main
[2.6.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.6.0
[2.5.1]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.5.1
[2.5.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.5.0
[2.4.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.4.0
[2.3.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.3.0
[2.2.2]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.2.2
[2.2.1]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.2.1
[2.2.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.2.0
[2.1.2]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.1.2
[2.1.1]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.1.1
[2.1.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.1.0
[2.0.1]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.0.1
[2.0.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.0.0
[2.0.0-beta.1]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.0.0-beta.1
[2.0.0-beta.0]: https://github.com/InstaZDLL/waveflow-server/releases/tag/v2.0.0-beta.0
