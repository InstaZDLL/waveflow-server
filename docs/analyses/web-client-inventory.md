# The web client as it is: an inventory before the redesign

> Survey of 2026-12-29, taken read-only against `main` at `c69651cb`
> (2.6.0-beta.1). It is step 0 of the
> [redesign plan](../plans/web-client-redesign-plan.md): what every screen can
> do, who sees it, and what it asks the server, so that a new look loses
> nothing.
>
> **How it was taken, and how far to trust it.** The files under
> `webapp/src` were read in full by three readers working in parallel, one per
> area; their reports are condensed here. Five of their more surprising
> findings were then checked by hand against the code (§7 marks them). The
> rest is a reading, not a test: nothing was run, no screenshot was taken and
> no timing measured. §9 lists what this step still owes.
>
> **Status as of 2026-12-29:** current. No code was modified.

Paths are relative to `webapp/src/`. Labels are the English strings.

## 1. The addresses

None of them moves in the redesign, with one exception since step 3: the
albums are at `/albums`, `/` is the home page, and `/explore` is new.

| Area | Addresses |
|------|-----------|
| Library | `/` (home), `/explore`, `/albums`, `/albums/$albumId`, `/artists`, `/artists/$artistId`, `/songs`, `/genres`, `/genres/$genre`, `/favourites`, `/history`, `/stats`, `/mixes/$mixId`, `/my-requests`, `/search`, `/playlists`, `/playlists/$playlistId`, `/folders?folder=`, `/tracks/$trackId/edit` |
| Listening | `/random`, `/playing?view=lyrics\|immersive`, `/queue`, `/radio`, `/podcasts?channel=&view=discover` |
| Settings | `/settings` (account), `/settings/playback`, `/settings/scrobbling`, `/settings/shares`, `/settings/upload?folder=`, `/settings/admin` |
| Maintenance | `/maintenance` (goes to the first section the account may use), `/maintenance/attention?category=`, `/missing`, `/quality?verdict=`, `/duplicates`, `/requests`, `/musicbrainz?of=artists&state=` |
| Outside the shell | `/login`, `/login/oidc`, `/login/oidc/invitation`, `/share/$token`, `/offline`, not found |
| In the shell, no library needed | `/authorize`, `/radio`, `/podcasts`, everything under `/settings` |

Legacy addresses redirect and must keep doing so: `/shares`, `/upload`,
`/admin`, `/attention`, `/missing`, `/quality`.

Two addresses are fixed from outside the client: **`/settings/scrobbling`**
(the server's Last.fm callback redirects to it with `?linked=&destination=`)
and **`/authorize`** (native clients open it).

State held in the address, which a redesign must leave there: the playing
view, the open podcast and its Discover view, the folder, the attention
category, the quality verdict, the MusicBrainz list and state, the upload
folder. Everything else — sorts, filters, the search text, the statistics
period — is component state and is lost on reload today.

## 2. Who sees what

This is the part a design made as an administrator and owner gets wrong.

**Two roles, on two axes.** An account is `admin` or `user`. In each library
it is `owner`, `manager` or `listener`. The rules live in
`state/library-scope.tsx`:

| Rule | True for |
|------|----------|
| `mayCorrectTracks` | owner or manager of the library |
| `mayManageMissing` | owner or manager, or an administrator |
| `mayUploadTo` | owner or manager, and the library accepts uploads |
| `mayPlaceCanvas` | owner or manager, and the library accepts canvases |

They are asked of the **item's own library**, not the active one, except on
Folders.

**What a listener does not see:** the edit pencil on a row; "Edit tags" and
"Move to folder…" in the track menu; every write on Folders (new, rename,
move, delete, drag, file by disk); the artist's image menu and its split
button; lyrics upload and removal; pinning a version; the canvas panel; the
Upload section; every Maintenance section but Quality, and there "Analyse
again".

**Route guards.** Everything in the shell needs a session; without one the
address is kept in `sessionStorage` (`waveflow.after-login`) and returned to
after sign-in. `/settings/admin` redirects a non-administrator home. No other
route is guarded: each Maintenance page and the Upload page gate themselves
and say which lock is shut.

**Maintenance sections.**

| Section | Shown to |
|---------|----------|
| Needs attention, Duplicates, Requests, MusicBrainz | owner or manager |
| Missing files | owner or manager, or an administrator |
| Quality | every member |

So an administrator who is only a listener in a library sees Missing files
and Quality. The menu follows the active library: changing it in the picker
changes the sections.

**The rail.** "Maintenance" shows when at least one section is the account's
(Quality is everyone's, so in practice always). "My requests" shows when the
account has asked before, or one of its libraries takes requests. "Settings"
always. The library picker shows only with two libraries or more.

**No library.** Every screen but Settings, Radio, Podcasts and `/authorize` is
replaced by "No library yet" — with "Add a library" for an administrator,
"ask the administrator" for anyone else.

**Podcasts.** Managing (subscribe by address, unsubscribe, reload, refresh
every feed, delete an episode) is the server's `can_manage`. Subscribing from
the directory is open to every account while podcasts are on. Downloading and
removing a download follow per-episode flags the server sends.

**What the server's configuration switches off**, each with its own wording
in place of the control: no OIDC provider; OIDC-only (no password fields at
sign-in or account creation); auto-start to the provider; inside the Home
Assistant ingress (OIDC sign-in and link, Last.fm connect and share creation
become explanations); Subsonic disabled; no public address (shares); uploads
closed; the update policy fixed by the environment; workers off; transcoding
unavailable; quality analysis off; MusicBrainz off, and which fields it fills;
requests off; podcasts off; the radio directory off; the podcast directory
unavailable.

## 3. The shell and the player

**Frame.** Skip link, rail (brand, library picker, navigation, account foot
with Settings and Sign out), the page, the player bar, and for an
administrator the update dialog. On a phone: a header with the brand and the
picker, a bottom bar of six entries (Albums, Search, Now playing, Favourites,
Playlists, Queue) and "More", a sheet holding everything else and the only
sign-out there.

**The rail today:** four pinned tiles (Albums, Artists, Songs, Search);
Library (Genres, Folders, Maintenance, Recently played, Statistics, My
requests, Favourites, Playlists); Listening (Now playing, Random, Queue,
Offline, Radio, Podcasts).

**A tab switch waits.** A click prefetches the destination's first query and
holds the current screen for up to 1.5 s, the link marked busy, then
navigates — unless the user went elsewhere or clicked again to cancel.

**The player bar** is hidden with nothing to play. For the queue: cover
(a link to the album), title, artist, shuffle, previous, play, next, repeat
(off, all, one), a scrubber committed on release, mute, volume, a link to the
queue. For a station or an episode ("aside"): its image, name, a "Live" badge
or the channel, play or stop, "Stop and close", a scrubber for an episode
only; no shuffle, repeat, previous or next.

**What keeps the sound alive.** The player's provider wraps the whole
signed-in shell and its two audio elements are never in the DOM, so no page
change touches them. A redesign must keep it above whatever swaps. One of the
two is audible at a time: starting a station or an episode pauses the queue
without clearing it, and playing from the queue drops the aside.

**Kept on the server, not in the browser:** the queue, its current track and
position (written 400 ms after a change, on pause, on seek); bookmarks;
episode resume positions (every 15 s, on pause, seek and close; deleted at the
end).

**Kept in the browser** (`localStorage`): `waveflow.volume`,
`waveflow.replayGain`, `waveflow.library`, `waveflow.theme`,
`waveflow.themeFollowSystem`, `waveflow.locale`, `waveflow.update.dismissed`.
Shuffle, repeat and mute are kept nowhere.

**Also true of the player:** tracks play through a stream ticket, cached
until five seconds before it expires; a track kept offline plays from the
service worker with no ticket; ReplayGain applies to the queue only and its
audio graph is built inside a click; a play is reported when a track starts
and again past its half; shuffle is a reading order and the queue page always
shows queue order; the Media Session carries title, artist, album and cover.
There is **no gapless, crossfade, sleep timer or quality choice** in the web
player.

**Keyboard, in all:** Space plays or pauses; Left and Right seek five
seconds; ignored in a field and with a modifier. Nothing else. `Ctrl K` will
be new.

**The cover's light.** The playing cover is sampled into `--glow` and
`--glow-deep` on the root; the scrubber sets `--played`, which draws the wave.

**The library feed** polls every library's events every 15 s and refreshes
what changed, so a scan or an upload shows without a reload.

## 4. Library

**Shared by every list**

- **The song row** (`components/catalog/song-table.tsx`): the title cell is
  one button that plays the list from that row; a version mark when a track
  has several; each credited artist a link; a five-star rating (arrow keys;
  the current star clicked again clears it); a heart; the edit pencil for
  those who may; the caller's own controls. Classes mark the playing row, a
  selected one, a dragged one and the drop line.
- **The track menu has no visible trigger.** It opens by right click, the
  ContextMenu key, Shift+F10, or a long press of 500 ms. In order: Play; Add
  to queue; Watch the clip (when the track has one); Download; Keep for
  offline / Remove the offline copy (where the browser can); Go to album; Go
  to each credited artist; Properties; Edit tags and Move to folder… (owner
  or manager). It is the only way to Download, Offline, Properties and the
  clip.
- **Properties**, a dialog of seven sections, each omitted when empty: File,
  Tags (with what the file says beside a correction), Credits (from the file
  and from MusicBrainz, never merged), Loudness and tempo, Real quality
  (verdict, where the highs stop, bits in use, a spectrum, a spectrogram on
  request), Versions (with pinning), Lyrics (sheets, download, upload and
  removal).
- **Long lists are windowed** above a hundred items, and the measurements —
  columns, gaps, row heights — are **read from the computed CSS**. A restyle
  changes them; the estimates in the code (61 px a song row, 250 px an album
  card, 76 px a queue row) will need revisiting.
- **Covers** load lazily with the session, as decorative images; the
  placeholder is the title's first letter or an icon.
- **Dialogs are native `<dialog>`**: Escape and a click outside close them
  and focus returns to what opened them, except while a write is in flight.

**Each screen**

- **Albums** (`/`): sort (title, artist, recently added, recently played,
  most played, favourites, year — the last four also *narrow* the list to
  albums that have a play, a star or a year); a client-side filter; the mix
  shelves above the grid when nothing is filtered; cards with Play and Add to
  queue over the cover.
- **Album**: hero (ambient cover, title, artist, year, count, duration), Play
  album, Add to queue, the track table, "More by" the same artist. No album
  favourite, rating or menu.
- **Artists**: a filter and an alphabetical list. **Artist**: hero with
  portrait and banner, the credit lines for where each image comes from
  (TheAudioDB's terms require the banner's), the image menu (change portrait,
  search Deezer, automatic portrait, change banner, no banner), "Split into N
  artists", About with biography, MusicBrainz facts and link, similar artists
  in the library, most played here, and the discography in six sections
  (Albums, EPs, Singles, Live, Compilations, Appears on). No "play artist".
- **Songs**: eight sorts; pages of 200 behind a "Load more" button; the play
  button says "loaded" until the end is reached; **no filter, on purpose**.
- **Genres** and **Genre**: tiles with counts; Play, and "Play this genre at
  random".
- **Favourites** (tracks only, every library), **Recently played** (at most
  fifty distinct tracks, one request each), **Mix** (fixed for the day).
- **Statistics**: a period (7 days, 30 days, 12 months, all time), totals, a
  timeline, top tracks, artists, albums and genres, the first and last listen.
- **My requests**: each with its state, phase, delivery and missing tracks;
  Withdraw, armed by a first click.
- **Search**: a field with a 250 ms delay; artists, albums, tracks; then,
  where the library takes requests, "Not in your library?" with a MusicBrainz
  lookup and a request dialog.
- **Playlists**: create; import an `.m3u`/`.m3u8` with a dry run that names
  what did not resolve and why; own tiles with a mosaic cover, a public badge
  and a menu (Add queue — which *saves the player's queue into the playlist*
  —, Save as .m3u8, Visible to every account, Delete with no confirmation);
  "From other accounts"; and **smart playlists**: an inline editor of up to
  twenty conditions over fifteen fields, a sort, a limit, a preview. A smart
  playlist has no page: its tile plays it.
- **Playlist**: hero, Play, Add to queue, the menu; for its owner, up, down
  and remove on each row, and dragging a row with a fine pointer; a status
  announces the new position.
- **Folders**: breadcrumbs; sub-folder cards that are links, drag sources and
  drop targets; "To sort"; New folder, Rename, Move…, Delete, File by disk
  folders, Upload here; rows with checkboxes, Shift-click for a range, and a
  picked row dragging the whole selection; a selection bar (Play, Add to
  queue, Move to a folder…, Add to a playlist…, Clear).
- **Track editor**: title, sort title, year, track and disc numbers,
  MusicBrainz recording, comment, artists and genres one per line; beside each
  corrected field what the file says and "Restore the file's value"; then the
  canvas panel, the only place a loop is placed or removed.

## 5. Listening

- **Random**: a hundred tracks drawn afresh at each visit; Play, Add to
  queue, Draw again.
- **Now playing** follows the queue's track only, never a station or an
  episode. Three views in the address: **Detail** (cover with its canvas,
  names, the file's quality, the lyrics beside it when a sheet exists and
  under it otherwise, "Watch the clip"); **Lyrics** (a synced line is a button
  that seeks to it; the sung line stays centred by scrolling the list, never
  the page); **Immersive** (a modal over the page with its own previous, play
  and next, because it covers the bar; left with `replace` so that Back does
  not reopen it). Opening a clip pauses the music and closing it resumes at
  the clip's position.
- **Bookmarks**: "Save this position" in the header; "Saved positions" under
  any view, one per track, each row playing its track and offering "Forget".
- **Queue**: the tracks in queue order, windowed; play from one, remove one,
  Play from start, Clear queue with no confirmation.
- **Radio**: the account's stations as cards (play or stop, Edit, Delete with
  a confirmation, the address, the station's page); a dialog of four fields
  that locks while saving; then "Find a station" in the directory: name,
  order, genre, country, results with play, Add, "In your stations", "Load
  more". A station is refused — play and Add both disabled — when it is
  clear-text on a secure page, or HLS in a browser that cannot play it.
- **Podcasts**: Shows and Discover; subscribe by address for those who
  manage; the channel list (cover, count, a failed fetch and its reason,
  "Episodes", "Unsubscribe"); the episodes panel (the account's share of the
  download room; for each episode its date, length, state, resume position,
  a progress bar while it downloads; Play, Download, Remove the download,
  Delete); the directory (top shows of the server's country, search, genre,
  Subscribe or Open). Above 64rem there are two panels and the first channel
  opens by itself; below, the episodes open under the list on request. The
  channel is polled every two seconds while a download runs.

## 6. Settings, Maintenance and the pages outside

**Settings**

- **Account**: the theme picker (fourteen presets as native radios under
  Light and Dark, "Follow the system", a note when a preset has no pair),
  the language; the identity provider (link, unlink with the password);
  registered clients (register, the secret shown once, revoke); the Subsonic
  password (change, switch off, the key shown once; **no way to create one
  here**, by design).
- **Playback**: ReplayGain mode and preamp, in this browser; transcoding for
  the account's apps — a default and one row per app, on the account.
- **Scrobbling**: one row per destination with its health and counters, link
  and unlink; "Listens only you can decide about", each sent again or thrown
  away.
- **Shares**: share the player's current queue (at most 400 tracks), a
  description, a visit limit; the link shown once; the list with visits and
  Delete.
- **Upload**: gated twice, then a picker and a list with one progress bar a
  file — fingerprinted in a worker so that a duplicate is known before it is
  sent, chunked, resumable. No cancel control.
- **Administration**: a live scan; libraries (register and scan; who may see
  each, with roles; name, folder, four switches; deletion by typing the name);
  accounts (create, enable and disable, rotate the Subsonic credential, link
  or invite at the provider, API tokens, delete); who is playing now;
  transcoding; updates; workers (register, the token shown once, enable, new
  token, delete).

Every Settings section ends with the source offer — the version, the licence
and the link to the source. It is the AGPL's §13 and it stays.

**Maintenance**

- **Needs attention**: twelve categories with counts; the tracks of one, or
  for "Artists to split" a list to decide (Split, Keep as one) and one of
  decisions to undo.
- **Missing files**: select, purge the selected or all, and what was purged
  but can still be restored.
- **Quality**: the analysis's live state, "Analyse again", a verdict filter,
  a format filter, a table that opens Properties.
- **Duplicates**: one group per recording; show this one, unpin, delete a
  received file through a dialog that previews what goes with it.
- **Requests**: three groups (to decide, in progress, finished); Approve —
  through a MusicBrainz edition dialog when none is named —, Refuse, Stop,
  Try again, Abandon; the policy for asking; what each worker may do in this
  library.
- **MusicBrainz**: enrol the library; the pass and "Compare now"; albums in
  five states and artists in four, each row with Accept, Refuse, Undo, Look
  again; "Accept all" and "Accept those your albums vouch for".

**Outside the shell**

- **Sign-in** is also the first-run setup: with no account yet it asks for
  the setup token and creates the administrator. With a provider it offers
  it, and offers nothing else when passwords are off.
- **OIDC return** and **invitation**: no controls, a message, a way back.
- **`/authorize`**: what the client asks, who is signed in, "Use another
  account", Authorise, Cancel.
- **A share link**: its own player, fetched exactly once because a request
  counts as a visit.
- **Offline**: the tracks kept in this browser, playable with no network and
  no session.
- **Not found.**

## 7. Easy to lose, and worth keeping in view

- **Seven secrets are shown once**, as plain text with no copy button.
- **Three ways of confirming** coexist: a button armed for four seconds; a
  warning with Cancel and no timeout; typing the name. And many destructive
  actions confirm nothing at all — deleting a playlist, clearing the queue,
  revoking a token, unsubscribing a podcast. A redesign should decide this
  rather than inherit it.
- **"Could not load" is never drawn as "empty"**: each list has three
  distinct texts.
- **Loading differs by page**: Albums, Songs and Statistics keep their header
  while loading; the others drop it.
- **Things that poll**: the queue of jobs, the quality analysis (3 s),
  MusicBrainz (5 s, then 30 s), a downloading podcast (2 s), who is playing,
  the library feed (15 s).

Checked by hand because they were surprising, and all five hold:

1. **A playlist cannot be renamed** from the client. `api/playlists.ts` has no
   such call.
2. **The track menu cannot add to a playlist.** The only ways are the
   selection bar on Folders and "Add queue" on a playlist.
3. **A bookmark does not seek.** Pressing one plays its track from the start;
   the saved position is only displayed.
4. **The queue cannot be reordered.**
5. **The web player asks for no format**: no quality choice on a ticket.

The first four are things the prototype shows working. They are features to
build, not paint, and belong to the plan's list of defects fixed alongside.

## 8. The client and the API

The client's thirty-one resource files under `api/` name 174 calls. Of the
server's routes under `/api/v2`, the ones the web client appears not to use
are those made for other clients: `/sync/*` (the desktop), `/oauth/token`
(native clients), `/catalog/lookup`, `/libraries/{id}/tree`,
`/libraries/{id}/tracks`, and `/podcast-episodes/newest`. That last one could
feed a home page. This list comes from matching paths as text and is **not
exact**: paths built with a query string or a template did not all match.

What the home page of the plan needs is all answered today: mixes, the saved
queue, history, albums by newest, playlists with `updated_at`, favourites.
What the Manage overview needs was **not** established: the client has no
call for a count of accounts or a week of listening for the server as a
whole. Statistics are per account.

## 9. What this step still owes

- **Reference screenshots** of the client as it is. Playwright is not run on
  the workstation; they are to be taken in CI or on the test machine.
- **Timings** on a fixed library, to compare after the redesign. Not taken at
  the time; 2.6.0 was measured beside the new client in step 9 instead, and
  the figures are in §6 of the
  [redesign plan](../plans/web-client-redesign-plan.md).
- **The data to test against**: twenty thousand tracks and a hundred and
  fifty playlists. Generated on a real server for step 9, and not kept as a
  fixture; the e2e mock server still builds a small catalogue.
- **The exact path-by-path match** of §8.
- Files the readers did not open: `lib/offline.ts`, `lib/replay-gain.ts`,
  `lib/cover-light.ts`, and the stylesheets, where the breakpoints live.
