# RFC-036 — Received files, filing that follows the disk, and one row per track

- **Status**: Proposed
- **Implemented by**: #587 (decision 1), #588 (decisions 2 and 3), #589
  (decisions 4 to 6, on the server; see *As built* under decision 6), #590
  (of decision 8, the page and the pin), #595 (of decision 8, the
  deletion of a received file), #599 (of decision 8, the unlink out of
  the writer gate), #600 (of decision 8, an account's deletion out of
  it; see *As built* under decision 8) and #601 (decision 9, the web
  client). Decision 7 is not built. The *Status* field above never flips in
  this project; this line is the one that says what is running.
- **Date**: 2026-12-26
- **Revised**: 2026-12-26, after an external review. A version is now bounded
  to one album and its groups are drawn by a stated rule (decision 4); only
  the tracks concerned are computed again, and the change is announced
  (decision 5); the lists a person made show what they name (decision 6);
  `same_track` is a link that proves no bytes (decision 7); the deletion has
  a protocol (decision 8); and the disk is filed before what was received
  (decision 3). Then, after a second reading: which track an offer is
  answered with when it would redraw the groups (decision 7), and a path
  that waits for its removal is reserved (decision 8). Then, after the
  review of the pull request: what separates two albums today (decision 4),
  cleared measurements (decision 5), the filed folders and the snapshot a
  mirror reads (decision 6), and the fields an identity carries, an offer
  that lacks one the spec reads, and the room a batch needs (decision 7).
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-008](RFC-008-receiving-a-file.md) (receiving a file:
  decisions 2 and 8 are amended here),
  [RFC-012](RFC-012-library-browser.md) (the filed tree; its filing by disk
  folders is amended here), [RFC-016](RFC-016-audio-quality-analysis.md) (the
  measured quality, which ranks two versions) and
  [RFC-021](RFC-021-library-lifecycle-and-scan.md) (the purge a deleted file
  goes through)

## Problem

A library was opened to uploads and the desktop app sent it what it thought
was missing. Three things went wrong, and each is the server doing what it was
specified to do.

1. **The first file failed until its folder was made by hand.** The server
   makes `.waveflow-managed` itself, on the first fragment
   (`src/services/uploads/transfer.rs`). Where the account it runs as may not
   write at the library's root, that fails and the fragment answers `503`.
   Turning `accepts_uploads` on checks nothing, so the operator learns it from
   a failed transfer and a line in the log.
2. **Every track sat in To sort.** The filed tree is not the disk (RFC-012
   decision 1). Filing by disk folders exists
   (`POST /libraries/{id}/folders/from-disk`), runs on request only, and
   leaves out the Received folder. A library whose music is sorted on disk
   opens unsorted, and a received track is never sorted by anything.
3. **Albums listed their tracks twice.** The negotiation compares bytes
   (RFC-008 decision 2). A file that differs from the server's copy by one tag
   or one encoder is other bytes, so it is accepted; its tags name the same
   album, so the album gains a second copy of the track.

Four things were decided on 2026-12-26, and this RFC is written around them:

- **a file whose track the library already holds in another form is refused
  before it moves**, unless the client asks to keep both, and the refusal
  names the track that stands for it, so that the client links to it;
- **a track held in several versions is one row for every client**, the
  Subsonic façade included;
- **To sort empties itself**: after a scan the unfiled tracks follow their
  disk folders, and a received track is filed by its tags. On by default, set
  library by library;
- **several root folders for one library are another RFC.**

Nothing here moves, renames or rewrites a file the operator put in a library.
One decision deletes a file, and only one the server received itself.

## Decision 1 — a library that takes files proves it can

Turning `accepts_uploads` on makes `.waveflow-managed` at the library's root,
if it is missing, and writes then removes a probe file in it. If either fails
the change is refused, `422` with the code `library_not_writable`, and the
flag stays off. The web client says which library, and that the folder must be
writable by the account the server runs as. `docs/guides/operations.md` gains
the two usual causes: a `:ro` mount, and a share owned by another account than
`WAVEFLOW_UID`.

A library already open when this ships is checked at boot, and a failure is a
warning in the log naming the library. It is not closed: its operator opened
it, and a boot does not undo a setting.

The check is made once, where the setting changes. The first fragment keeps
its own `create_dir_all`, because a folder can be removed afterwards.

Two things the first reading of this decision left unsaid:

- **the command line does not try the folder.** `library set-uploads` is
  often run as another account than the server's (`docker exec` is root): a
  probe from there would prove the wrong thing, and leave a folder the server
  cannot write in. It says so when it opens a library, and the check at boot
  is the one that covers it. Run beside a server that is already up, it
  leaves the folder untried until that server starts again, and an upload
  in between fails at its first fragment, as it did before this RFC. That
  is accepted: the command writes to the database and has no way to ask a
  running server for anything, and the route is the way to open a library
  with the check;
- **an open library moved to another folder** is tried at the new one, and
  the move is refused the same way.

The root itself is never made by the check: a root that is not there is a
disk that is away.

## Decision 2 — after a scan, unfiled tracks follow their disk folders

`library.file_from_disk`, `1` by default, existing libraries included. While
it is on, every scan that completes ends with the pass of
`src/services/library_folders/disk.rs`, as it stands: unfiled tracks only, one
transaction, nothing walked, each folder recorded against the disk folder it
mirrors (`library_folder_disk_source`). A track somebody filed stays where it
is.

Two consequences, both accepted:

- **an existing library is filed at its next scan** without anybody asking.
  It is the point of the default, and it moves no track that was filed;
- **"unfiled" stops being a place a track can be kept in** while the setting
  is on: a track taken out of its folder is filed again by the next scan. A
  library whose owner sorts by hand turns the setting off.

The route stays, for a library with the setting off. The web client's button
stays with it and is hidden while the setting is on.

## Decision 3 — a received track is filed by its tags

A track under `.waveflow-managed` has no disk folder worth mirroring. While
`file_from_disk` is on it is filed, at the commit that creates it and, for
those already there, after a scan. That second pass runs **after** the disk
pass of decision 2, so that rule 1 below sees the folders the scan just
mirrored. The first rule that applies:

1. **where its album already is.** If every filed track of the same album in
   this library is in one folder, it goes there. A received track joins the
   folder the album's files were mirrored into;
2. **`<album artist>/<album>`**, at the root of the filed tree, made if
   missing and recorded against that pair so a second track finds the same
   folder, under the same rules for names that collide and for the caps as
   the disk pass;
3. **nowhere**: a track with no album or no album artist stays in To sort.

As in RFC-012, a tag corrected later moves nothing: the track is filed, and a
filed track is never moved by the server.

## Decision 4 — what "the same track in another form" means

Tracks are compared inside a **set**: the available tracks of one library
that share the same non-null `album_id` and the same non-null `track.pid`.

**The album is in the rule, whatever the spec says.** `track.pid` is the track
spec evaluated over the file's tags, already stored and indexed per library
(`track_library_pid_idx`). Its default
(`musicbrainz_trackid|albumid,discnumber,tracknumber,title`,
`src/config/pid.rs`) reads the MusicBrainz **recording** identifier first
(`src/storage/catalog/identity.rs`), and one recording sits on its album and
on every compilation that carries it. The hint alone would take a track out of
one of them. So the album is required beside it, and a track with no album is
a version of nothing.

**Inside a set, groups are drawn by one rule.** The tracks are ordered by
duration, then by id. The first opens a group; each next one joins the group
being filled if its duration is within three seconds of that group's
shortest, and opens a new group otherwise. So no group spans more than three
seconds, and what the groups are depends on the set, never on the order the
files arrived in. Three files of 180, 182 and 184 seconds are a group of two
and a track alone. Tracks of one group are **versions** of each other.

The duration is the guard against the tags being wrong: a hint that names two
recordings of different lengths names two tracks.

What follows, and is accepted:

- **two albums stay two albums.** Under the default spec a MusicBrainz
  release identifier decides alone when the file has one: the same record
  under two of them has two album ids, and two files with the same one are
  one album whatever their titles say. Without one, two titles or two album
  artists make two album ids. Nothing is grouped across them, and grouping
  albums is not in this RFC;
- **a release date separates nothing today.** The default album spec names
  `albumversion` and `releasedate`, and the source the scanner evaluates it
  over answers neither (`TrackIdentity::tag`, `src/storage/catalog/identity.rs`).
  Two editions with the same album artist and title, and no release
  identifier, are one album now, and their tracks can be versions of each
  other. That is the album the listener already sees as one, so one row per
  track is the right answer for it; the duration keeps a remaster of another
  length apart. Making those two attributes read is a change of album
  identity, which re-identifies albums, and is not made here;
- **an arrival can redraw the groups of its set.** A fourth file of 178
  seconds makes the groups 178 and 180, then 182 and 184. It is the price of
  a rule that does not depend on history;
- **an instance whose track spec was changed groups by that spec**, inside an
  album. A spec that names too little groups too much there; the duration is
  what stands in the way, and the documentation of `WAVEFLOW_PID_TRACK` says
  so;
- **after a spec change the groups are gone until the next scan**, which
  writes the hints back.

Never across libraries: RFC-008 decision 9 stands, and a group that crossed a
library's edge would be the oracle it forbids.

## Decision 5 — one version stands for the track

Among versions, one is **preferred**, by the first difference in this order:

1. the one a manager pinned (decision 8);
2. lossless over lossy, a lossless file RFC-016 measured as carrying a lossy
   signal counting as lossy;
3. the higher sample rate, then bit depth, for lossless; the higher bitrate
   for lossy;
4. a file the operator filed over one under `.waveflow-managed`;
5. the older `created_at`, then the lower id.

The result is stored: `track.version_of`, null on a preferred track and on a
track with no other version, the preferred track's id on the others. It is
stored rather than computed where it is read, unlike RFC-016's verdict,
because every listing of songs filters on it.

It is derived, and computed again **for the sets concerned and no others**:
the set of a track an upload committed, of a track a measurement finished
for, of a track pinned or unpinned, of a track whose availability changed,
and the set a track left when a correction changed its album or its hint.
The whole library is computed at the end of a scan, by the migration that
adds the column, and **when its measurements are cleared**: rule 2 reads
them, so `request_quality_analysis`, which drops a library's, computes that
library in the transaction that drops them, and `use_quality_decoder`, which
drops at boot what another analyser or FFmpeg build measured, computes every
library it took a row from. A ranking never rests on a measurement that is
gone, analysis turned off or not.

**The change is announced.** Each track whose `version_of` or `version_count`
changed gets an `upsert` in the library event stream (RFC-007), in the
transaction that changed it. A client that keeps a mirror reads the track
again and learns both fields; it is not asked to work the groups out.

**A pin is on a track, not on a group.** It holds for whatever group that
track is in after the groups are drawn again. Two pinned tracks that end in
one group: the pin made last wins, and the other is kept for the day they
part. A pinned track that is unavailable is not in any set, so its pin does
nothing until it comes back; purged, the pin goes with the row.

The last rule is what keeps a group from flipping: a new arrival of equal
quality never takes the place of the track people already play.

## Decision 6 — every listing shows the preferred version, and every id still answers

A track whose `version_of` is set is left out of **what is browsed**: an
album's tracks, an artist's, a genre's, the song list, search, the random and
discovery lists, on the native API and on the Subsonic façade alike. An
album's song count and duration are counted the same way.

**A filed folder is browsed too.** Decision 3 puts a received track in the
folder its album is in, beside the version already there, so a folder's
tracks, To sort and their counts leave the same tracks out. The filed tree
is the native API's alone: the Subsonic façade browses by artist and album,
and `getMusicDirectory` on an album is the album's listing above. Two
entries show everything, because they are for the person who manages the
files: Received, and the page of decision 8.

**The snapshot a mirror reads stays whole.** RFC-007 sends a client whose
cursor expired back to `GET /libraries/{id}/tracks`, and the events before
the snapshot would never bring back a track it left out. So that route is
not among the browsed listings: it answers every track of the library as it
does today, unavailable ones included and with its `q` as well, and each
carries `version_of` and `version_count` (null and one for an unavailable
track, which is in no set). The song list a person browses is
`GET /api/v2/songs`, which is filtered. A client that mirrors reads the
fields and draws one row; one that does not yet read them shows what it
shows today.

It is **not** left out of anything addressed by id. `GET /tracks/{id}`, a
stream, the queue and the Subsonic `getSong` answer for a version as for any
track.

Nor is it left out of **a list a person made**: a playlist's entries, an
account's favourites and rated tracks, its play history, on both surfaces
(`getStarred` and `getStarred2` included). Those lists name tracks, and show
the tracks they name. A favourite set on a version is in the favourites
whichever version is preferred today, and a playlist that holds a version
plays that version.

On the Subsonic façade no response changes shape. What changes is which songs
a listing names, as it does when a file is removed. The clients validated
against the frozen contract are run again on a library with versions before
the release that carries this.

The native track gains `version_of` and `version_count`, and
`GET /tracks/{id}/versions` lists a group with, for each, its path, format,
measured quality and whether it was received.

**User data is not merged.** A favourite, a rating or a play count set on a
version stays on it, and stays visible where the paragraph above says. What
is not done: the album's row for the preferred version does not show a
favourite set on another version of its group. "What is still open" says so.

### As built

What the pull request for decisions 4 to 6 settled where the text above left
room, or departs from it:

- **the columns are filled at boot, not by the migration.** The order of
  decision 5 reads RFC-016's verdict and draws groups by a rule that is not a
  query; written twice, in SQL for the migration and in the code, the two
  would drift. Every boot draws every library again, after the measurements
  of another analyser are dropped and after a changed track spec cleared its
  hints, which is also the first boot that has the columns. A library whose
  fields already say what its sets say is read and left alone;
- **the pin, rule 1 of decision 5, came with decision 8**, the page that
  sets one;
- **`GET /api/v2/songs` is narrowed in the orders that browse** (by name,
  artist, album, newest, random, by year, by genre) **and not in those that
  list what an account rated, played or starred**, which are lists a person
  made;
- **a smart playlist names each group once, and reads its rules over every
  version.** Rules choose its tracks, not a person, so it shows no track
  twice; but a rule on what the account did, a star, a rating or a play, is
  kept by the file it was done on. A group is answered by the version that
  stands for it when that one passes, and otherwise by one that does. A
  playlist somebody filled keeps what it holds;
- **a group is found by what any of its files says.** Two files of one
  recording can carry two titles: search matches every version and answers
  the one that stands for the group, and a playlist imported by artist and
  title resolves to it. An artist's songs are read from the credits of the
  file that stands for the group: the lists built on them, top songs,
  similar songs and the local neighbours, count and balance by that file's
  own credits, and a credit only another version carries would enter them
  under no name;
- **a share holds files.** An album shared is expanded into every file it
  holds when the link is made, as before: a link whose only id for a track
  was the version shown that day would stop playing it the day that file
  goes;
- **a version's rank does not touch `updated_at`.** The scan reads that
  column as evidence that a file no scan has stamped arrived after its walk
  began; the fields change, the event says so, and the column stays;
- **the disk listing shows files.** `GET /libraries/{id}/tree` is the
  operator's view of what is on disk, in every folder and not only in
  Received, and it leaves nothing out. So do the quality pages and the
  joined-credit candidates;
- **To review does not flag a track for its own versions' number**, and
  does not list a version that stands for nothing; another track that shares
  a number with either is still flagged. Its probable duplicates go by title
  and credits, so they list the versions that agree on those and not every
  group: `GET /tracks/{id}/versions` is what lists a group, and decision 8's
  page what will list them all;
- **filing a version that is not shown is recorded and not seen**: its
  folder lists it the day it stands for its group;
- **the MusicBrainz pass still reads every file of an album.** Two versions
  look like one track too many to a release comparison; narrowing it changes
  the signatures of the albums concerned, and is left to a change of its
  own.

## Decision 7 — the negotiation hears what the file is, not only its bytes

An offer may carry an `identity`: the duration, and the tags the scanner
builds a track from, as the tag mapper of `waveflow-core` gives them — title,
artist and artists, album, album artist and album artists, the compilation
flag, genre, year and release date, disc and track numbers, the ISRC, and
the MusicBrainz recording, release and artist identifiers: the fields of
`CatalogTrackInput` an identifier can be read from. A
client is never asked for a hint or an album id: it cannot know the specs,
nor the credit decisions of RFC-015.

**A field that is not sent is not an empty tag.** An identity names each
field it carries: a key with `null` says the file has no such tag, a key
left out says the client did not read it. The evaluation of the album spec
and of the track spec notes each attribute it reads, and an offer is looked
up only if it carried every one of them that the scanner fills from the
file, **and every field such an attribute is worked out from**:
`albumartistid` reads the album artist and, when the file has none, the
credits, which come from the artists, the artist and the compilation flag
(`album_artist_display`, `src/storage/catalog/identity.rs`); `albumid` in
the track spec reads everything the album spec reads. The implementation
keeps that list beside the code that reads, and the test of the paragraph
below fails when the two part. If one of those is missing, or the spec
reads `folder`, which no client can say, there is no lookup and the offer
is `accepted`: the file is received and grouped by what the scan reads. An
instance set to `genre,title` so compares a genre the file has, never one
assumed empty.

**An attribute the scan reads as empty is empty here too.** A spec can name
a tag the scanner's source answers nothing for, as the default album spec
does with `albumversion` and `releasedate` (decision 4). The scan of the
file evaluates it to nothing, so the negotiation does the same and asks the
client for no such field: the two evaluations run the same code over the
same input, and an offer under the default specs is looked up. The day the
source answers one of them, it joins the fields an identity carries.

**The server computes, with the scanner's own code.** The announced fields
fill the input the scanner applies (`CatalogTrackInput`), and the album id
and the hint come out of the same functions (`track_pid` and the album's).
There is one implementation, and a test holds it: for a set of files that
includes a compilation, a joined credit with a decision and one without, and
a file with no album artist, the identity a client reads from the file gives
the album id and the hint the scan of that file gives.

`present` is looked for first, on the bytes, as today. **A session the
account already has open for those bytes comes next, and is handed back as
today**, identity or not: the client had started sending them, on an answer
it was given, and there is no route that closes a session, so `same_track`
answered over one would leave its reservation counting until it expired for
a file the client was told not to send. Finished, it is a version like any
other received (decision 5). Then, for an offer
with an identity and without `keep`, the offer is placed in its set as
decision 4 would place the file: by its album, its hint and its duration,
with the tracks already there. If the group it lands in holds a track, the
verdict is a new one:

| Verdict | Meaning | What follows for the client |
| --- | --- | --- |
| `same_track` | the library holds this track in another form | nothing to transfer; `track_id` is the preferred version of that group |

An offer lands in one group, by the rule, so it never matches two. An offer
whose album the library does not hold, or with no album, matches nothing and
is `accepted`.

**The group is the one the file would be in, and the answer is a track of
it.** Placing the offer can draw the groups differently from how they stand:
with a version of 180 seconds whose preferred version is one of 182, an
offer of 178 would stand with the first and apart from the second. The
`track_id` answered is the one decision 5 prefers **among the tracks already
in the group the offer lands in** — here the track of 180 seconds, not the
one stored as preferred today. And **the negotiation writes nothing to the
catalogue**: a file that is not sent redraws no group, and no `version_of`
moves because an offer was made.

### Two links, and only one proves bytes

`present` and `same_track` both carry a `track_id`, and they do not mean the
same thing. The desktop already records how a link was proved (its
`exact_full_hash` links), and `same_track` is a second kind, never the first:

| What the link allows | `present` | `same_track` |
| --- | :---: | :---: |
| Skip the transfer | yes | yes |
| Resolve a playlist entry to a server track | yes | yes |
| Say the two files are the same bytes | yes | no |
| Play the server's copy in place of the local file, unasked | yes | no |
| Hide or remove the local file as a duplicate | yes | no |

The server's part of that is the verdict's name: it never answers `present`
for other bytes. The rest is the client's, and is written here so that both
sides hold the same table. A playlist the desktop pushes names the `track_id`
of either link, so it resolves on the server with no file sent. No second
mechanism is added for playlists.

An offer with `keep: true` skips that lookup: the file is received and
becomes a version. That is how a better copy is sent on purpose.

Three things this does not change:

- **an announced identity establishes nothing** (RFC-008 decision 3). It
  avoids a transfer. A file that is received is grouped by what the server
  reads in it at the commit, whatever was announced;
- **a client that sends no identity is answered as today**, and never sees
  the new verdict. Its files are received, and decision 6 keeps the album
  clean anyway;
- **the lookup is bounded to the target library**, like `present`.

The batch route's body limit is counted from the batch limit, at 160 bytes
an offer (`negotiation_body_limit`, `src/app/state.rs`): 33,024 bytes by
default, which fifty offers with their tags do not fit in. So both move
together. An identity is at most 2,048 bytes as the server writes it back,
compact, and one over that is refused for its offer (`422`); a batch is cut
to 50 offers when any carries one; and the route's limit becomes the larger
of today's and 50 × 4,096 + 1,024 bytes, twice what fifty such offers take
written compact. The limit is on the bytes of the body, as for every route:
a client that indents its JSON past it is refused `413` before anything is
read, and the guide says to send it compact.

RFC-008 decision 8 said "no replacement". It still holds: nothing is
replaced. A better copy sent with `keep` becomes the preferred version by
decision 5, and the other file stays where it is.

## Decision 8 — a page of duplicates, a pin, and deleting what was received

`GET /libraries/{id}/duplicates`, for owners and managers, paged, lists the
groups of the library with their versions as in decision 6. A group whose
versions share a `full_hash` is marked `exact`: the same bytes at two paths.

Two actions:

- **pin**: `PUT /tracks/{id}/preferred` makes that version the group's, and
  `DELETE` gives the choice back to decision 5. A pin is for the library,
  not per account, and decision 5 says what becomes of it when groups change;
- **delete a received file**: `DELETE /tracks/{id}/file`, specified below.

RFC-008 decision 8 left deletion out of scope and said there might be a route
one day. This is that route, and it stops at the server's own folder. A file
the operator filed is never deleted, renamed or moved by the server: for an
exact duplicate among those, the page shows both paths and the operator acts
on the disk.

### Deleting a received file

*Specified again on 2026-12-27, after the page and the pin were built
(#590): the first text rested on three things the code does not do. What it
said and why it was dropped is at the end of this section.*

**What may be deleted.** A track whose `relative_path` is exactly
`.waveflow-managed/<full_hash>.<extension>`, with its own `full_hash`: the
name the server gave it (RFC-008 decision 5). Nothing under `.delivery`, and
nothing reached through a link. Anything else is `404`, as is a track the
caller does not manage.

**What refuses it, `409` each**, read in this order, the first two before
anything is written:

- **a scan of the library is running.** The request takes the library's scan
  lock (`try_lock_library`), as the purge does, and holds it to the end of
  its transaction;
- **it is the last one.** A track with no other available version is not
  deleted by this route. The page is for duplicates; removing the only copy
  of a track is not offered here;
- **somebody else is on that name.** An upload session of the library for
  the same hash and extension, whoever opened it, or a worker's job in
  `publishing` whose manifest names the track or its path. Either may be
  between putting a file under that name and making its track. Sessions
  that have expired are swept first, as a negotiation sweeps them, so that
  one nobody will finish does not refuse the deletion until its turn comes.

A worker's job that is only claimed or delivering records nothing about the
tracks it was told the library holds, so it refuses nothing. One that was
answered `present` for these bytes and names the track in its manifest
after the track is gone has that manifest refused when it is accepted, as
any manifest naming a track that is not there is.

**The order, and what a crash leaves.** SQLite and the disk share no
transaction, as in RFC-008, and here the row goes first:

1. one transaction, under the scan lock and the writer gate:
   - the refusals above are read again, in it;
   - the removal is recorded: `managed_file_removal`, with the library, the
     relative path, and **the library's root as it is then**;
   - the track's set is drawn again without it (decision 5), **before the
     row goes**. The track is first marked unavailable, and the versions
     that pointed at it let go and announced, exactly as the scan's sweep
     does for a file it no longer finds; then the set is drawn. A version
     that then stands for the group, or stands alone, is announced, which a
     row deleted first would hide from the draw, its `version_of` already
     emptied by the deletion;
   - the track is deleted as RFC-021's purge deletes one, with the same
     journal entries for the accounts concerned. The purge writes no library
     event, because the scan wrote one when it marked the track missing;
     here the track was there, so this transaction writes its `delete`;
   - an audit row.
2. the file is removed (below);
3. the record is removed.

The quota needs nothing: it is computed, from the sizes of the library's
available tracks, what its open sessions declared and what its workers'
deliveries reserved, so the row gone is the bytes given back.

**Removing the file is one question and one unlink, in one hold of the
writer gate, by a task nothing can cancel.** The question is the one the
upload sweep already asks before it removes a file under a final name
(`let_go_of_final_name`, `src/services/uploads/sweep.rs`), in one
transaction, the track and the sessions in one statement so that they are
read in one state of the database: is there a track of the library at that
path, whatever its availability, an upload session of the library for that
hash and extension, or a job in `publishing` that names the path?

- **a track**: the record is removed and the file stays. It is that
  track's. A pass rarely gets to say so: the transaction that makes a track
  at a recorded path, an upload's commit or a publication, removes the
  record itself;
- **a session or a publication, and no track**: nothing is done, and the
  record stays. Whoever is there may make a track of the file, or leave it:
  a session that sent the wrong bytes, a publication abandoned after it
  found the file in place. Until one of the other answers is read, the path
  stays out of the scan's reach, and the next pass asks again;
- **nobody**: the file is unlinked and the record removed;
- **the disk refuses**: the record stays, and the next pass asks again.

The unlink has no time limit and is not given up on, for the reason the
sweep gives for its own: one abandoned still runs to its end, after the gate
is free, and could then land on a file a commit has just put there. So the
question and the unlink run in a task of their own, detached from the
request or the pass that started it, holding the gate until the unlink has
answered.

The gate is the server's one writer, so a disk that never answers an unlink
holds every write of every library, not this one's alone. The sweep carries
that exposure today, for sessions that expire; this route adds a way for a
manager to reach it. Two things bound it, short of removing it: the file is
looked at first, under the gate and with the sweep's own bound (`LOOK`), and
a disk that does not answer the look keeps the record and is not asked to
unlink; and nothing is unlinked on a root that is not there. What is left is
a disk that answers a look and then hangs on the unlink.

**That is closed before this route is in a stable release.** A library on a
share that stops answering is an ordinary thing for a server people run at
home, and it must not stop the writes of every other library. The
deletion's own pull request may be built as written above; the route is
not registered in a stable release until a change of its own, to this
route and to the sweep of expired sessions together, has made these hold:

- **an unlink runs outside the writer gate, and with no transaction open.**
  What protects the name meanwhile is said under the gate before the gate
  is let go: this name is being removed;
- **everything that can put a file under a name reads that first**: an
  upload's commit before its rename, a worker's publication before its
  move, and the scan, which already leaves a recorded path alone. Whether
  they wait for the removal or go round it is that change's to decide, and
  it moves a rename under a check it does not have today, which is why it
  is not folded into the deletion;
- **the sweep of expired sessions lets go of a final name the same way**,
  so that the exposure it carries today goes with this one;
- **the removal survives a stop of the server**, and what finds it
  afterwards finishes or gives it up without a second decision: asked
  twice, it does once.

These were first written as one row doing both, saying that a file is to
go and that its unlink is in flight. The text below keeps them apart, and
says why: the record says the first and survives a stop; the second is the
process's own to know, and is kept in its memory.

Its tests, beside those below: an unlink that does not return in one
library leaves a write to another library answered; a file received again
under the name is not the one an older removal unlinks; a server stopped
during a removal takes it up again, and taking it up twice changes nothing;
and two passes on one record unlink one file once. How it is done is
written below, under *Removals out of the writer gate* (#596).

**What "the file" is.** The recorded root must still be the library's, must
exist, and must not itself be a link, as decision 1 asks of a root before it
writes there. The path is then resolved as a stream resolves one, links
refused at every component whatever the library's own policy, and must be a
plain file in `.waveflow-managed`. Then:

- **the file is not there, its folder being there**: it counts as removed;
- **the root or the folder is not there**: a disk that is not mounted. The
  record stays;
- **the path leads through a link, or is not a plain file**: it is not a
  file the server put there. The record is removed and nothing is touched,
  with a warning in the log.

**And it must still be the bytes its name says.** A record can wait: the
disk refused, or was not mounted, and between the transaction and the pass
that gets to the file, somebody with a shell may have put other bytes under
that name. A path that checks out says nothing about that. So a pass reads
the file and computes its hash before it asks anything, **outside the
gate**, as a commit hashes what it received, and notes the length and the
modification time it read them at:

- **the hash is not the one in the name**: the file is not the one whose
  deletion was asked. The record is removed, nothing is touched, and the
  log says so with the path and both hashes. The next scan reads that file
  as it reads any other it finds;
- **the file cannot be read**: the record stays, as for a disk that refuses;
- **the hash is the name's**: the pass goes on to the question. Its look
  under the gate, which it already takes, compares the length and the
  modification time with those noted: if either moved, nothing is unlinked,
  the record stays, and the next pass hashes again.

What is left is a file replaced, by something other than the server, in the
instant between that look and the unlink, with its length and its time kept
or the swap made inside the hold. No call the server can make closes that:
an unlink names a path, not a content. Everything the server itself does to
that name takes the gate or is seen by the question.

**Nothing waits for a removal, and nothing has to.** A file reaches a final
name in three ways, and each is seen by that question before it can be
harmed:

- **an upload's commit** renames outside the writer gate, but its session
  was opened under it, at the negotiation, and is deleted in the transaction
  that makes the track. From the rename to the track there is a session;
  after it there is a track. One thing removes a session under a commit
  today, and is changed: **deleting an account** takes its sessions with it
  by cascade, whatever one of them is doing. A commit between its rename
  and its track is then on a name nothing says it is on, and, the server
  stopping there, its file is left with nothing that remembers it, for the
  next scan to make a track of. That is so before this decision; this
  decision would add a removal able to delete that file under the commit.
  So the deletion of an account, which stays the one transaction under the
  gate that it is, first makes sure of its sessions, in that same hold and
  after the refusals it already has (an account that is not there, the
  caller's own, the owner of a library), so that a deletion they refuse
  has changed nothing:
  - **a session whose lock is held refuses the deletion**, `409`: a
    transfer or a commit is at work on it. The lock is tried and never
    waited for, since the commit that holds it will want the gate; the
    administrator asks again once it is over. Each lock the deletion takes
    is kept to the end of the hold, so nothing starts on a session behind
    it, and no session is opened for the account meanwhile, a negotiation
    needing the gate to insert one;
  - **each session is emptied before its files are touched**: its row set
    back to nothing received (`next_chunk` and `received_bytes` at zero), in
    a write committed on its own within the hold, as a commit that finds its
    staged file gone already does (`abandon`,
    `src/services/uploads/transfer.rs`). A row never says more than the disk
    holds, whatever stops the deletion after that;
  - **its files are then let go of under the sweep's guards**: the
    staged file removed, the final name left unless nobody else is on it
    (`let_go_of_final_name`). That function drops the row of an expired
    session only; here the rows are not its to drop, and go with the
    account in the transaction that follows, expired or not;
  - a file that will not go keeps the account: the deletion fails, as a
    sweep that cannot remove a file keeps its session, and is asked again.

  The account is there with its sessions, or neither is. What a deletion
  that fails on a file, or a server that stops between the files and the
  transaction, leaves behind is an account still there, to be deleted
  again, and sessions that have received nothing. The negotiation hands
  such a session back to a client that offers the file again, as it does
  any open session, and the transfer starts from the first fragment: over
  the staged file if the stop left it, which is at most as long as what is
  sent again, or into a new one. Without the emptying, the row would keep
  its count, the transfer would resume at an offset of a file that is no
  longer there, and only the commit would find out, reading a hash that is
  not the one declared and abandoning the session then: a whole transfer
  sent for nothing. A session nobody takes up again is dropped by the sweep
  when it expires, as any other.

  No session disappears under a commit any more. And as a second line, **a commit whose session
  is gone when it comes to make its track makes none, and lets go of the
  name** the same way (`let_go_of_final_name`), rather than leave a track
  to an account that no longer exists;
- **a worker's publication** puts its file in place while its job is
  `publishing`, a state entered under the gate with the manifest's rows, and
  its tracks are made in the transaction that ends that state;
- **a scan** would index a file it finds there. Two things are added to it,
  and the second is not a refinement: the sweeper's pass takes no scan lock,
  so a scan can be reading the library while a record waits.
  - a path a record names, **and that no track of the library holds**,
    joins the paths the apply holds back (`reserved_paths`,
    `src/storage/catalog/apply.rs`, read in the write transaction of each
    batch, and today only a publication's, under the same condition). A
    track at the path is the library's: the same bytes received again, whose
    record a pass has not removed yet. The scan must go on seeing its file,
    or it would mark a track gone whose file is there;
  - the scan leaves such a path out of what it found **before it reads the
    file**. Held back only at the apply, the file would already have been
    read, and a missing track's place claimed for it; and a removal landing
    between the read and the apply would leave the batch writing a track for
    a file that is gone.

So the same bytes sent again while a removal waits are simply received: the
negotiation finds them on no track and opens a session, the commit renames
onto the name, over the file that was waiting if it is still there, and
makes a new track. The removal, run before, during or after, finds the
session or the track and lets the file be. What stands under a final name is
read, measured and hashed by every commit and every publication that finds
it there, so a file left behind is never taken for what it is not.

**Who starts a pass over the records.** The request itself, once its
transaction has committed; the upload sweeper, at each of its passes; and
the server as it starts serving. Not the initialisation every command of the
CLI runs beside a live server. The scans of the boot do not wait for it: a
recorded path is out of their reach until its record is gone. A pass run
twice changes nothing.

**A record does not outlive what it was about:**

- **the library is deleted**: its records go with it, and the files stay,
  as every received file of a deleted library does (RFC-021 decision 5);
- **the library's root is moved**: a record whose root is no longer the
  library's is removed and its file left where it is, under the old root,
  with everything else that was there. A relative path is never resolved
  under a root it was not recorded for. A pass reads the library's root in
  the hold in which it unlinks, and a move takes the gate, so a pass
  already started unlinks under the root it compared or not at all.

**A root does not move under an open upload.** A move is refused today
while a worker's session of the library exists
(`src/services/library_lifecycle/edit.rs`), and not for a member's: a
session's files are found from the library's root as it is when they are
looked for (`session_target` in `transfer.rs`, the sweep's read in
`sweep.rs`), so one opened under a root and transferred, committed or swept
after a move writes and clears a folder its bytes never were in. That is so
before this decision, and a removal that trusts the sweep's question is not
built on it. The move, in its transaction under the gate:

- is refused, `409`, while a session of the library has not expired, or has
  its lock held, tried and never waited for, as an account's deletion tries
  it;
- drops the rows of the sessions that have expired, their locks kept to the
  end of the hold. Their files stay under the old root with everything else
  that was there: a library is moved off a disk that died as well as off
  one that works, and a session whose file can no longer be removed must
  not hold the library on it.

A sweep that read a session and its root before the move acts under that
root, the one the session was opened on; one that reads after the move finds
no row.

**Nothing is restored.** RFC-021's grace window keeps a purged track's row
because its file may reappear. This file will not: the track is deleted at
once and is not among the purged tracks that can be restored. The same bytes
sent again are a new track with a new id, and the confirmation in the web
client says so.

**What was set on that version goes with it.** The favourites and the
ratings accounts put on that track, and its entries in their playlists, are
deleted with the row, as the purge's are, each account's journal saying so.
They are not carried to the version that stays: nothing reads a favourite
through the group ("What is still open"), and moving one account's entry
onto another track is a decision this route does not take for it.

**The manager is told before agreeing, so there is a read that says it.**
`GET /tracks/{id}/file/removal`, for whoever may delete, writes nothing and
answers what a deletion asked now would do: the three counts, over every
account and naming none, and what stands in the way of a deletion as
things are, if anything: the last version, or somebody on the name. It
does not promise the deletion's own answer, and cannot, writing nothing:
it takes no scan lock, and it sweeps no session, where the deletion sweeps
the expired ones first. So a session on the name is answered with whether
it has expired. One that has is most often gone by the time the deletion
has swept, and sometimes not, the sweep keeping a session whose lock is
held or whose file will not go; the client says so and still offers the
deletion, which alone decides. The confirmation shows the counts in so
many words rather than as "this cannot be undone". They are what was true
when it was read: the `DELETE` answers the counts it actually removed,
which a favourite set meanwhile makes different, and the client shows
those once it is done.

**What the first text said, and why not.** It had a record reserve its path:
an upload's commit and a worker's publication were to wait for the record to
go, the commit finishing the removal itself under the writer gate before it
renamed, through `final_name_is_held`. That function has one caller, a
commit whose received file cannot be read, and decides whether to leave the
file; a publication never asks it, and a commit renames before it takes the
gate. Making either wait meant moving a rename under the gate for the sake
of a route used a few times a year. The question above leaves both where
they are, but for the commit that finds its session gone, and closes the
case the first text did not see: a second session for the same bytes, open
before the first one's track exists, which "no available track and no
publication names the path" let through. It also had a file already gone
count as removed whatever was missing, which a disk not mounted would have
answered for every record.

### Removals out of the writer gate

*Written on 2026-12-27, after the deletion was built (#595), for issue
#596. What is built of it is said at its end.*

**Where the gate is held across the disk today.** Five places remove a file
under a library's root while they hold the server's one writer:

- the pass that removes a deleted received file (`uploads/removal.rs`): its
  question and its unlink are one hold;
- `settle_final_name` (`uploads/sweep.rs`), which unlinks the file a
  session's commit left under its final name. Three things call it: the
  sweep of expired sessions, wherever it is run from (the sweeper, a
  negotiation, a worker's delivery, the deletion of a received file), an
  account's deletion, and a commit that finds its session gone;
- an account's deletion again, for each session's staged file
  (`let_go_of_session_files`, as it was then);
- a commit whose file the catalogue cannot read, which moves it back under
  its staging name or removes it (`uploads/transfer.rs`);
- the abandonment of a worker's publication, which deletes the files it
  moved (`worker_jobs/publication/actions.rs`), and looks at each of them
  first with no bound at all.

The first three are what #596 names, and what the two pull requests of
this section close between them. The last two are left as they are, and
"What is still open" says so: each is its own change, to code this
decision does not otherwise touch.

**One way to remove a final name: a record, and the pass.** The deletion
already has both. A record (`managed_file_removal`) says a file under a
name is to go, survives a stop, keeps the scan off the file, and is taken
up by a pass that reads the file before it removes it. So
`settle_final_name` no longer unlinks, and neither does anything that
calls it; the commit that takes its file back and the abandonment of a
publication still do, as said above. It asks what it asks today, of the
database alone, and where it would have unlinked it writes a record, in
the transaction that drops the session's row; for a commit that finds its
session gone, which has no row to drop, in a transaction of its own, in
the hold of the gate that commit is in:

- for a track at the path, another session for those bytes, a track of
  another library on the file, or a record already there, it writes no
  record, as today it unlinks nothing;
- for a publication that names the path, it writes no record either, and
  hands the file to that publication as today (`renamed`), so that an
  abandonment still takes it back;
- for nobody, it writes the record, **whether a file was seen under the
  name or not**, and looks at no disk to decide. The look the sweep takes
  before the gate cannot be what decides: another session's commit, whose
  file the catalogue could not read, leaves that file to this session when
  it finds this one on the name (`final_name_is_held`), and drops its own
  row; that can happen after the look and before the hold, and the file
  would be left with nothing that remembers it. The look under the gate,
  which sees it today, is what goes. So most records are made for a name
  with no file, a session that never committed: the pass finds nothing
  there and removes the record, at the price of a look per expired
  session, outside the gate.

A record made this way is read like any other: the pass hashes the file and
removes it only if it holds the bytes its name says. That is narrower than
the sweep is today, which removes whatever stands under the name once
nobody else is on it, bytes the session never sent included. A file that is
not the name's is left where it is, with a warning, as the deletion leaves
one.

The session's reservation goes with its row, while the file may stand
until the disk lets go of it: for that time its bytes are counted nowhere.
Today the sweep keeps the session, and its reservation, while the file
will not go. The quota is a bound on what is received, and this file is
one the server is removing; it is not counted again.

**The unlink leaves the gate.** The pass keeps its order up to the unlink:
the file read and hashed outside the gate, then, in one hold and one
transaction, the record still there by its generation, the libraries the
file is in, the question, the look. Where it unlinked, it now closes that
transaction, which only read, and then, still in the hold, enters the name
among **the names being unlinked**, a set the process keeps in memory, and
lets the gate go. Nothing that can fail stands between the name entering
the set and the unlink being called. The unlink runs with no gate and no
transaction, without a bound and not given up on, as before. When it
returns, whatever it returned, a second hold removes the record, or leaves
it for the next pass if the disk refused. **The name leaves the set on
every way out of the pass from the moment it entered**: the unlink
returned, the second hold could not write, or the task itself ended some
other way. A name left in the set would be closed to every commit until
the server was started again.

**What a disk that never answers still holds.** Not a write, and not a
scan. It holds the task that called the unlink, and the removal of that one
file. So that it holds nothing else, a pass waits for one record's task as
long as it waits for a file to be read, two minutes, and goes on to the
records behind it, the task left to finish on its own; the passes that
follow find the name in the set and leave it. Writes being answered and
removals going forward are two things, and only the first is what the
route's stable release waits for.

**Why the set is in memory, and the record on disk.** They say two things.
The record says a file is to go, which stays true across a stop. That an
unlink of the name may land at any moment is true only of the process
whose unlink it is, and for as long as it runs: written beside the record,
it would outlive the unlink at the first write that failed, and a name
would be closed to every commit until somebody restarted the server; and a
second process started on the same data, to clear what the first left,
would clear what the first is still doing. In memory it cannot be wrong:
it is entered under the gate and leaves when the call returns. The table
needs no column, and a start of the server has nothing to undo.

**What reads the set, under the gate, before it puts a file under a
name:**

- **an upload's commit**, in a hold of its own, before it renames, and
  before it resumes on a file already under the name. A name being
  unlinked is not renamed onto: the commit answers `503`, its session
  kept, and is asked again. That is the rename under a check it does not
  have today. The session expires as any other; a client that comes back
  after that offers the bytes again, and is given a new one;
- **a worker's publication**, the same way, before it moves a file into
  place and before it counts on one it finds there. A name being unlinked
  is not a block of the publication, which waits for its owner or for a
  start of the server: the job stays `publishing` and is taken again at
  the next pass of the workers' sweeper.

Neither waits. A removal whose disk never answers would hold a waiting
commit for as long; refused, the client decides. And on such a disk the
rename would not have returned either.

**Why a check before the rename is enough.** A name enters the set in the
hold that asked the question, and the question finds a session of the
library for those bytes, or a publication that names the path. So of a
commit and a removal on one name, one of two things is true. The commit's
session was there when the question was asked: the removal spares the file
and enters nothing. Or it was not: the name was entered before the session
was opened, a negotiation needing the gate to insert one, and the commit
reads the set before it renames. A publication's rows are written under
the gate when its manifest is accepted, and stand in the same way.

This rests on one thing the code holds today and must go on holding:
**a session's row goes only under its lock, or with its library.** The
sweep, an account's deletion and a root's move each take the lock; a
commit drops its own; a library deleted takes its records with its
sessions. Anything added that drops a session row another way breaks the
argument, not only the session.

**The scan.** It leaves a recorded path alone where it reads and where it
writes, for a path no track holds. Two things change, because the sweep
writes records with no scan lock, and because the unlink is no longer in
the hold that removes the record:

- **the pass takes the scan lock of every library the file is in, its own
  included**, without waiting, as it takes the others' today (#595), and
  decides nothing while one of them is being scanned. A scan that read the
  file before its record was made is then still running when the pass
  comes; the record stays, and the scan's write holds the path back;
- **those locks are let go with the gate, before the unlink.** A scan that
  starts after that reads the records first, and leaves the file out. For
  that to hold for a library rooted inside another, a scan leaves out, and
  holds back where it writes, a file that **any** library's record names,
  by the place it stands at, not only its own library's by their relative
  path.

So a disk that does not answer an unlink holds no scan, of its library or
of one that contains it.

**A library moved or deleted while one of its names is being unlinked.**
Either, asked of the server, is refused, `409`, as a move is under an open
upload: the server knows what it is unlinking. A deletion has its own
reason: the library's records go with it, and with them what keeps the
scan of a library rooted inside it off the file, whose unlink is still to
land. From the command line beside a running server neither sees the set,
as neither sees a session's lock. A move then lets the unlink land under
the root the library has left, on a file that was read, whose bytes were
its name's, and whose deletion was asked. A deletion leaves the second
hold with no record to remove, and, for a library rooted inside the one
deleted, a scan that may write a track for a file about to go, which its
next scan calls missing.

**Two passes on one record.** The second finds the name in the set and
leaves the record to the first. A stop of the server leaves a record and
no set: the pass at start reads the record as it reads any, a file gone a
record removed, a file there read and removed. Taken up twice, it does
once.

**An account's deletion, with no disk under the gate.** Two holds, and the
disk between them:

1. one hold of the gate, one transaction, as today: the refusals, in
   their order (an account that is not there, the caller's own, the owner
   of a library); the account's sessions read; each one's lock tried,
   never waited for, a held one refusing the deletion; **those sessions**
   emptied, by their ids, so that no row says more than the disk holds.
   The locks are kept to the end;
2. **no gate**: under each session's lock, its staged file is removed, as
   the sweep removes one. A file that will not go ends the deletion
   there, the account kept and its sessions empty;
3. one hold of the gate, one transaction: the refusals are read again,
   since an account can be given a library, or its deleter lose the right,
   while the disk was at work. Refused there, the account is kept as a
   deletion that fails on a file keeps it: its sessions empty and their
   staged files gone, which the first hold could not know it would come
   to. The account's sessions are read again: one
   that is not among those locked was opened since the first hold, and the
   deletion answers `409` and is asked again, that session untouched, row
   and files. Otherwise each final name is settled, which writes records
   and touches no disk, and the account goes with its sessions.

What is left is what the sweep has too: a staged file on a share that
never answers keeps its session's lock, and an account whose session is
there cannot be deleted until the server is started again. No write of any
library waits for it. What does wait is what waits on that lock, as on the
lock of a commit stuck on its file: once the session has expired, each
negotiation waits for it the few seconds a sweep gives a held lock; a
transfer or a commit of that session waits its request out; and its
library cannot be moved, a move needing the lock of a session it drops.

**The schema** does not change.

**What the tests hold**, beside the four above:

- a commit on a name being unlinked answers `503` and keeps its session,
  and commits once the unlink has returned;
- a publication on such a name stays `publishing`, unblocked, and goes
  through at a later pass;
- an expired session whose commit left a file under its name leaves a
  record and no session, and the pass removes the file; one whose file is
  not the bytes its name says leaves the file; one with no file leaves a
  record the pass removes; and a file another session's commit left to an
  expired one, after that one was looked at, is removed all the same;
- a scan running when a record is made writes no track for its file, and
  the pass waits for it; a library rooted inside another leaves out a file
  the other's record names;
- a second hold that cannot write leaves the record, and the name out of
  the set: the next pass takes it;
- a root is not moved, nor its library deleted, while one of its names is
  being unlinked;
- an account is deleted with a staged file that will not go kept, its
  sessions empty (not held by a test: see *As built*); with a session
  opened between its two holds, `409`; and
  with a library given to it meanwhile, refused, the account and its
  library kept, its sessions empty.

A test holds an unlink by a pause the services expose for it, as they
expose a session's lock: nothing in the server takes it.

**The order.** One pull request for the set, the pass, the two checks, the
scan and the sweep; one for the account's deletion. The first is what the
route's stable release waits for; the second closes what #595 added to an
account's deletion, and is asked for by the same issue.

**As built, the first of the two (#599).** The set, the pass, the two checks, the
scan and the sweep are built as written, with these readings:

- **the set is read without the gate** by a commit and by a publication.
  The text had them read it under the gate, in a hold of their own. Neither
  needs one: a name is entered only by a removal that found, under the
  gate, no session and no publication on it, and the commit's session has
  stood since its negotiation, as the publication's rows have since its
  manifest was accepted. So no name of theirs is entered while they work,
  and what they read was entered before: it is there or gone. A hold would
  have made a commit wait for the gate before it had read a byte;
- **the files of expired sessions are removed by the pass, at its next
  turn**, an hour by default, and no longer by the sweep that found them.
  Nothing takes the pass up sooner for them;
- **not covered by a test**: a publication on a name being unlinked, the
  check being the commit's on the same set; a scan that read a file before
  its record was made, which the hold-back where the scan writes is for;
  and a library rooted inside another whose scan is running when the pass
  comes;
- **the pass a deletion runs for its own file** decides nothing if a scan
  of the library has taken its lock in between: the file then waits for
  the sweeper's pass, the answer saying `removal_pending`;
- **nothing was added for a second hold that cannot write**: the record
  stays, the name leaves the set, and the next pass finds no file. No test
  makes a write fail there.

What *Deleting a received file* says of an account's deletion changes for
one of the two files: a **staged** file that will not go still keeps the
account, to be deleted again; a file under a **final** name is recorded,
the account goes, and the pass removes the file, or tries again if the disk
refuses. An administrator who deletes the account again finds none, and the
file's removal is the server's to finish.

**As built, the second of the two (#600).** An account's deletion is rebuilt as
written: two holds of the gate, each one transaction, and the staged files
removed between them under their sessions' locks. With these readings:

- **the two holds are taken whether the account has sessions or not.** One
  that has none still has its refusals read twice, and a session opened
  for it between the two refuses the deletion, `409`, as for any other;
- **the second hold finds the account by its id**, not by its name again:
  an account renamed meanwhile is still the one being deleted, and one
  gone is `404`;
- **a root is not moved from under the staged files meanwhile** because a
  move must take the lock of each session it drops, and this deletion
  holds them; nothing was added for it;
- **no more than eight staged files are being removed for accounts at
  once.** The deletions of several accounts no longer wait for one another
  behind the gate; on a disk that answers none of them each would hold a
  thread the scans also work on. Past eight, a deletion answers `503` as
  for a file that will not go, its account kept;
- **the audit row names the account as it is called at the second hold**,
  read there and not kept from the first;
- **a session's lock entry is let go on every way out**, for each session
  whose row is gone: with the account, or with a library deleted between
  the two holds, which takes its sessions and asks for no lock;
- **not covered by a test**: a staged file the disk refuses to remove, a
  deleter who loses the right between the two holds, a library deleted
  between them, and the bound of eight. The session opened
  meanwhile, the library given meanwhile, and a write answered while a
  staged file does not go, each have theirs.

- **no more than eight unlinks are out at once.** A pass takes its records
  one after the other, so that many are out only on a disk that answers its
  looks and no unlink; each holds a thread the scans and the hashing of
  what is received also work on. Past eight, a record waits for a later
  pass.

### As built

The page and the pin are built (#590). The deletion of a received file is
built as specified again above, but for the unlink taken out of the writer
gate, which is the change that must land before the route is in a stable
release; decision 7 not being built, neither is the place an open session
takes before `same_track`.

What the deletion adds to its text, or reads more narrowly:

- **`file_removed`** in the answer of the `DELETE`, beside the three
  counts: whether the file has left the disk when the request answers. A
  client that shows "deleted" for a file a disk refused would be lying.
- **A track that is missing is not deleted by this route**: it answers
  `404`. Its file is not there to remove, and the purge is what deals with
  it.
- **The disk is read before the track goes, too.** The request looks at
  the file and hashes it before its transaction, as the pass does after: a
  file reached through a link, or whose bytes are no longer those its name
  says, answers `404` and nothing is deleted. Left to the pass alone, the
  track would have gone for a file left where it is. A disk that does not
  say, away, too slow, or already being read for another request, is not a
  yes: the request answers `503` and deletes nothing. The read before the
  deletion does not look at the disk: it answers from the catalogue.
- **`file_removed` is true only for a file that is gone**: the record
  dropped and nothing under the name, in a folder that is there. A record
  dropped because the library moved meanwhile is not a file removed.
  **`removal_pending`** says beside it whether the server will try again:
  false with `file_removed` false is a file the server gave up on.
- **A file another library holds a track on is not deleted**: `409`.
  Nothing keeps a library from being rooted inside another's folder, its
  managed folder included, and the two then index one file under two
  paths; a duplicate in one may be the only copy in the other. The pass
  asks the same before it unlinks, for a library rooted there since, and
  decides nothing while such a library is being scanned: its scan may have
  read the file for a track it has not written yet. The sweep of expired
  sessions and an account's deletion ask it too, before they let go of a
  final name; they do not wait on such a scan, as the sweep never did, so
  a library rooted inside another's managed folder can still have a track
  written for a file a session's cleanup has just removed, which its next
  scan calls missing.
- **The pass runs beside the sweep of expired sessions, not behind it**: a
  sweep held up by one library's disk does not keep the removals the
  server owes from being taken up again.
- **The request deletes only the file the disk was asked about**: read
  again under the gate, a track whose root, path or hash is no longer the
  one looked at answers `409`, and is asked again.
- **A pass waits two minutes for one file to be read**, then leaves its
  record and goes on: a disk that stops answering there holds no gate, but
  it would hold the records behind it and the sweeper. A read that ends
  after that is kept for the pass that follows, so a file that only takes
  longer is removed at the next one, not read again from its first byte.
  Kept only where it rests on the file's bytes, with the length, the date
  and the time of the inode's last change the file had, and believed later
  only if it still has them. Where the system keeps no such time, on
  Windows, nothing is kept: a file that takes longer than two minutes to
  read is read again at each pass, and the look that precedes a decision
  rests on the length and the date alone, for the seconds between a read
  and what it decides.
- **The request waits ten seconds for its file to go**, then answers with
  what it knows, `file_removed` false and `removal_pending` as the record
  says: the pass runs on without it. And nothing after the transaction
  fails the request, whose track is already gone.
- **The sweep of expired sessions leaves a recorded file to its record**:
  with its track gone, a session can be opened for those bytes and expire
  having put nothing there, and the sweep would have removed, unread, a
  file the pass reads first. And **a sweep that read a session before a
  move** reads it again under its lock: gone, or its library on another
  root, it cleans nothing up.
- **The request answers for its own record**, and does not wait for every
  other record of the library to be read; the sweeper's pass takes them
  all, and one record that cannot be decided does not stop it at that one.
- **The scan holds back a recorded path only under the root it was
  recorded for**, as the pass resolves it only there.
- **The deletion and an account's deletion each run in a task of their
  own**, to their end whatever becomes of the request, as a commit does.
- **A commit that finds its session gone with its library** leaves the
  file where it is: a deleted library keeps its files (RFC-021 decision 5).
- **Not changed, and worth knowing**: a session whose library is on a disk
  that is not mounted reads as one with no files, here as in the sweep, so
  its account can be deleted and its staged file is left on the disk for
  when it returns. A disk that is away is told from a file that is gone
  by its managed folder not being there; a mount point that holds a
  `.waveflow-managed` of its own under the unmounted disk reads as a folder
  with no such file, and the record is dropped: nothing is deleted, and
  when the disk returns the file is there for the next scan to index
  again, the duplicate back. Nothing the server can read tells the two
  apart from the path alone. And the sessions' locks are the server's own:
  a root moved from the command line beside a running server does not see
  a commit at work in it; that commit then finds its session gone, and
  makes no track. An account is deleted only from within the server, the
  command line having no such command.
- **The read before the deletion** answers the sessions on the name as two
  counts, those that have expired and those that have not, rather than a
  list.
- **A root that is itself a link, or a managed folder that is one**, is
  read as a path that leads through a link: the record is removed and
  nothing is touched. A root that is there with no managed folder under it
  is read as a disk not all there, and keeps the record.
- **An expired session still on the name once the deletion has swept**
  refuses it like one that has not expired: the sweep kept it, its lock
  held or its file not gone.
- **The record goes with the track that takes the file** wherever a track
  is written, not in the commit and the publication each: the catalogue's
  one apply removes the record of the path it writes.
- **A move drops the expired sessions it finds** only if each one's lock is
  free: one whose lock is held refuses the move like a session that has not
  expired.

What was built as written: the page is for owners and managers, paged, with
each group's versions as decision 6 lists them and `exact` for two files of
the same bytes; the pin is on a track, for the library, the one made last
winning, doing nothing while its track is away. "Made last" is an order the
server keeps, not the clock's: each pin is written later than every pin of
its library. Pinning a track already pinned changes nothing, so a request
sent again does not pass over a pin made in between. A track that is away cannot
be pinned or unpinned: it answers `404` like any read of it. A track that is
in no group, alone or without an album, can be pinned: the pin changes
nothing then, and speaks the day the track has another version. And a pin
follows its track where the scan follows it: a file the scan reads as a
missing track moved, by its content or by its hint, is that track, pin
included. The page names a group by the tracks that point at the one that
stands for it, not by a count: between the sweep that lets a missing track's
versions go and the draw that follows, a track left alone is not listed as a
group of one.

## Decision 9 — the web client

- **Library settings**: the upload switch reports `library_not_writable` in
  place; a switch for filing after a scan.
- **Folders**: the Received entry stays. "File by disk folders" is hidden
  while the setting is on.
- **An album**: one row per track. A row with other versions carries a mark,
  and Properties gains a Versions section listing them, with the pin for a
  manager.
- **Maintenance**: a Duplicates page per library, with the pin and the
  deletion of received files, confirmed with the favourites, ratings and
  playlist entries that go with the version, read before it is asked
  (decision 8).

Strings in the nine locales.

## What the tests hold

- **enabling uploads on a root that refuses writes** is refused and leaves the
  flag off; the same root made writable is accepted and holds the folder;
- **a scan files what it found**, files nothing twice, and leaves a library
  with the setting off untouched;
- **a received track** joins the folder its album is filed in, makes
  `<album artist>/<album>` when the album is filed nowhere or in two places,
  and stays in To sort without tags;
- **two files with the same tags** are one row in the album, on the native
  API and through `getAlbum`, and both answer by id;
- **the same tags with durations ten seconds apart** are two rows;
- **one recording on its album and on a compilation** is a row in each;
- **180, 182 and 184 seconds** are a group of two and a track alone, in
  whichever order the three files arrive, and a fourth of 178 redraws them;
- **a track with no album** is a version of nothing;
- **a set changing emits an event** for each track whose fields changed, and
  none for the tracks of other sets;
- **two pins meeting in one group**, and a pinned track going missing and
  coming back;
- **a favourite on a version that is not preferred** is in the favourites and
  in `getStarred2`, and absent from the album's listing;
- **the announced identity** gives the scan's album id and hint for each file
  of decision 7's set;
- **the deletion**: refused during a scan, for the last version, while an
  upload session or a publication is on the same name, for a path outside
  the folder and through a link; a crash after the transaction is finished
  by the next start and by the sweeper, and a scan in between indexes
  nothing and moves no missing track onto the file;
- **what the deletion says**: a `delete` for the track and an `upsert` for
  each version whose fields it changed, the one that now stands for the
  group included, and the journal entries a purge would write;
- **the same bytes sent again while a removal waits**: the session opens,
  the commit makes a new track, and the removal, run before the rename,
  between the rename and the track, or after, leaves the file; a second
  session for the bytes, open when the deletion is asked, refuses it, and an
  expired one does not;
- **a session on the name that makes no track** (the wrong bytes sent, a
  publication abandoned after it found the file in place) keeps the record,
  the scan indexes nothing meanwhile, and the pass after it is gone removes
  the file;
- **an account deleted while one of its sessions commits or receives** is
  refused and left as it was; one deleted with sessions open, expired or
  not, leaves none of their rows and none of their files, staged or under a
  final name nobody else is on; the owner of a library is refused before
  any of its sessions is touched; and a commit made to find its
  session gone makes no track and leaves no file under the name;
- **a scan run after the same bytes were received again**, the record
  still there, sees the new track's file and marks nothing gone; and the
  commit that made that track removed the record;
- **a root that is not mounted** keeps every record, and the pass that
  follows its return removes the files;
- **a recorded path that has become a link** has its record removed and
  nothing touched;
- **a recorded file whose bytes were replaced** while its record waited is
  left where it is and its record removed; one whose length or time moves
  between the hash and the look keeps its record and is not unlinked;
- **a library with a member's session open** refuses a move of its root,
  and one whose sessions have all expired moves, their rows gone and their
  files left under the old root;
- **a deletion** answers the favourites, ratings and playlist entries it
  removed, and each account's journal carries them; the read before it
  answers the same counts and what stands in the way, an expired session
  marked as one the deletion sweeps first, and writes nothing;
- **an offer for bytes the account has a session open for** is handed that
  session, with an identity that would otherwise be `same_track`;
- **a record whose library was deleted, or whose root was moved**, removes
  no file;
- **an offer that would redraw the groups** is answered with a track of the
  group it lands in, and leaves every `version_of` as it was;
- **each rule of decision 5**, with the rules above it held equal, and a
  lossless file measured as carrying a lossy signal ranked below a genuine
  lossless one;
- **an arrival of equal quality** does not take the preferred place;
- **the negotiation**: `same_track` with the preferred id for an identity
  that matches, `accepted` with `keep`, `present` still first, and an offer
  without identity answered as before;
- **a commit whose file is not what was announced** is grouped by what was
  read;
- **another library holding the track** changes no verdict;
- **an offer that leaves out a field the spec reads** is `accepted`, where
  the same offer with the field `null` is compared; fifty offers with
  identities of the largest size, written compact, pass the body limit,
  and an identity over its size is refused for its offer alone; an offer
  with an artist and no `artists` key is `accepted` when the album spec
  reads `albumartistid`;
- **a folder holding two versions** lists one and counts one, and Received
  lists both;
- **`GET /libraries/{id}/tracks`** answers both versions with their fields,
  with and without `q`, where `GET /songs` answers one; and a mirror whose
  cursor expired, rebuilt from that route, holds both;
- **clearing a library's measurements** gives the preferred place back to
  the order without them, and emits the events;
- **deleting a file outside `.waveflow-managed`** is refused, and a listener
  gets a 404 on every route of decision 8;
- **a version made unavailable** gives its place to the next one, and a
  purged one leaves a track with no versions.

## Left out

- **Several root folders for one library.** Another RFC.
- **Grouping albums**: the same record in two qualities under two album ids.
- **Merging user data** across versions.
- **A preferred version per account.**
- **Acoustic fingerprints.** A version is what the tags say, within a
  duration.
- **Moving or deleting the operator's files**, and filing received files on
  disk by their tags (RFC-008 decision 5 stands).
- **The desktop app and the Android client**, which read this API on their
  own schedule. Decision 7 is of use only once the desktop sends an identity.

## The order of the work

1. Decision 1, server and web client. One pull request.
2. Decisions 2 and 3, server and the settings switch. One pull request.
3. Decisions 4 to 6 on the server: the migration, the computation, every
   listing, the Subsonic run. One pull request.
4. Decision 7 on the server. One pull request, then the desktop's.
5. Decision 8 on the server: the page and the pin (#590), then the
   deletion, a pull request of its own (#595), then the removals taken
   out of the writer gate (#596): one pull request for the deletion and
   the sweep, one for an account's deletion. The deletion is in no stable
   release before the first of those two.
6. The web client for decisions 6 and 8.

## What is still open

- **An unlink that never answers holds the writer gate** (decision 8), as
  the upload sweep's can today. Decision 8 says how it is taken out, for
  the removal of a received file, the sweep and an account's deletion
  (*Removals out of the writer gate*, #596); both of its pull requests
  are built.
- **Two removals stay under the gate** once that is built: a commit that
  takes back a file the catalogue cannot read, and the abandonment of a
  worker's publication, which also looks at each of its files there with
  no bound. Each could write a record and leave the disk to the pass as
  the sweep will; neither is specified here.

- **A favourite across versions.** It shows in the account's favourites
  (decision 6), and not on the album's row when another version is preferred.
  Reading favourites and ratings through the group would close it and is not
  specified here.
- **Three seconds** is chosen, not measured.
- **An instance whose specs read what an identity cannot carry** (decision
  7) gets no match, and receives the file as today.
- **The desktop's second kind of link.** The table of decision 7 is the
  contract; how the desktop stores a link that proves no bytes, and what its
  reconciliation does with one, is its maintainers' to write before decision
  7 is built on either side.
