# RFC-033 — External workers: one contract for the work the server does not do itself

- **Status**: Proposed
- **Implemented by**: the pull requests are listed here as they land, in
  [the order of the work](#the-order-of-the-work).
  [#514](https://github.com/InstaZDLL/waveflow-server/pull/514) is step 1: the
  registry, the worker token and `hello` (decisions 2 and 9, and the operator's
  switch of decision 10), with the administration panel. Step 2, grants and
  the queue (decisions 3 to 5), is
  [#516](https://github.com/InstaZDLL/waveflow-server/pull/516). Step 3,
  delivery, lands in two halves: the first — the edition read from
  MusicBrainz, sessions bound to the attempt, the shared ceiling, staging and
  what clears it — is
  [#518](https://github.com/InstaZDLL/waveflow-server/pull/518); the second
  — the manifest, the point of decision, reserved paths, the publication with
  its replay, retry and abandonment, and the `auto` policy — is
  [#521](https://github.com/InstaZDLL/waveflow-server/pull/521). Step 4, the
  request screens, lands in two halves as well: the first — the catalogue
  search, and the screen where a library's owners and managers decide its
  requests, set its policies and grant its workers — is
  [#524](https://github.com/InstaZDLL/waveflow-server/pull/524); the second —
  where a member searches, asks and follows a request, with
  `GET /api/v2/capabilities` of decision 9 — is
  [#526](https://github.com/InstaZDLL/waveflow-server/pull/526). The steps
  after it are still to come. The queue's revision of decision 8, which the
  native route returns and accepts, is
  [#520](https://github.com/InstaZDLL/waveflow-server/pull/520);
  `account:queue` itself is still to come. The claim of decision 5 hands a job
  that ends in a delivery only to a worker that could make it since
  [#535](https://github.com/InstaZDLL/waveflow-server/pull/535). The *Status*
  field above never flips
  in this project; this line is the one that says what is running.
- **Date**: 2026-12-11
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-002](RFC-002-waveflow-server-v2.md) (one binary, one
  set of domain services), [RFC-007](RFC-007-library-event-stream.md) (what a
  worker follows), [RFC-008](RFC-008-receiving-a-file.md) (how a worker hands
  a file over), [RFC-026](RFC-026-no-jukebox.md) (what the server will not
  become), [RFC-029](RFC-029-track-music-video.md) (the clip a worker may
  bring), [RFC-032](RFC-032-musicbrainz-library-enrichment.md) (the
  MusicBrainz client the request screen searches through)
- **Concerns**: [#503](https://github.com/InstaZDLL/waveflow-server/pull/503),
  whose worker protocol this RFC generalises; the operators who run workers;
  library owners and managers; every member whose account a worker may act on.

## Problem

The library only grows when somebody copies files into it. A set of things
people want from a music server sits just past that edge:

- **finding a missing record** — a member asks for an album the library does not
  have, and it appears once it has been found, fetched and filed;
- **following releases** — a release radar notices a new record by an artist
  the library holds, and proposes to fetch it;
- **completing what is there** — a music video for a track that has none, a
  missing track of an otherwise complete album;
- **arranging what is there** — playlists kept up to date by something other
  than a rule, or a queue an assistant reorders by mood as the evening goes.

None of it belongs in this binary. Fetching means `yt-dlp`, a BitTorrent
client, indexers, a VPN with a kill switch; arranging by mood means a model.
Each is a moving dependency, several have their own licences and legal
exposure, and every one would undo the design RFC-002 accepted: one binary,
SQLite, FFmpeg built minimal on purpose. RFC-026 refused a jukebox for the same
reason — a kind of runtime the server does not have.

So these jobs are done by **workers**: programs an operator runs beside the
server. The server's part is to own the queue, the permissions and the
catalogue, and to give every worker the same door. #503 built such a door for
one worker and one job; this RFC is the door for all of them, so that a second
worker, written by someone else for something else, plugs in without a new
protocol.

## What exists

### In #503

[#503](https://github.com/InstaZDLL/waveflow-server/pull/503) adds an
acquisition queue to the server, with a reference worker in a separate
repository. Its protocol has two halves.

- **The worker pulls**: it claims an approved request with a token of its own,
  holds it under a lease, heartbeats with its progress, and reports a status.
  The server keeps the queue and its audit trail in SQLite. This half is sound,
  and decisions 4 and 5 keep its shape.
- **The server also calls the worker**, at `WAVEFLOW_ACQUISITION_WORKER_URL`,
  for the catalogue search, a release's tracklist and its cover. A different
  worker would have to answer the same three routes the same way, so the
  contract would be one implementation's API.
- **The worker writes into the library's directory**, whose path it receives
  with each job. Worker and server must then share a disk and agree on paths,
  which that RFC leaves open.
- **One worker**, named by one token in the environment, declaring nothing
  about itself.

Its RFC is numbered 032 inside the pull request; that number now belongs to
RFC-032 on `main`.

### On the server

- **Credentials** carry `read`, `write` or `admin` (`src/api/access.rs`). A
  credential always belongs to an account and carries its authority.
- **Receiving a file** (RFC-008): a library opts in, the client announces the
  hash before the bytes, sends fragments under a quota, and the commit creates
  the track. The server names the file by its hash, inside a directory it owns
  in the library root, and never takes a path from the client.
- **The library event stream** (RFC-007): one stream per library, with a cursor,
  membership checked on each read.
- **A clip** (RFC-029) is found on disk beside its track. Receiving one was
  left out of that RFC "not refused for ever", pending an answer to RFC-008's
  question at the scale of a video.
- **The queue** of an account is read and replaced through `GET`/`PUT
  /api/v2/queue`; playlists and smart playlists have their own routes.
- **RFC-032** brings a MusicBrainz client, paced for the whole process.

## Decision 1 — a worker only ever calls the server

The server never opens a connection to a worker. A worker connects, asks for
work, reports, and hands files over, always as the client.

- **No worker address in the server.** No `WORKER_URL`, so no outbound request
  to an address an operator typed, and none of the request-forgery questions
  RFC-010 decision 10 had to answer for scrobbling destinations.
- **A worker can sit anywhere it can reach the server from**: behind a NAT,
  inside a VPN namespace with its kill switch, on another machine, several of
  them.
- **The catalogue search is the server's.** A member looking for a record to
  request searches through the server's MusicBrainz client (RFC-032 decision
  3), with its pacing and its User-Agent, and the answer is the same whichever
  worker will fetch the record — or none, while none is running. A worker is
  never on the path of a client's request.

What #503's push half did is redistributed: search, tracklist and cover come
from MusicBrainz and the Cover Art Archive through the server; everything that
needed the worker becomes a job the worker pulls.

## Decision 2 — a worker is registered, and holds a credential of its own

An administrator registers a worker: a name, a description, and the token it
will present, shown once and stored as a SHA-256 hash, like every other
credential here.

- **A worker is not an account.** It cannot sign in, has no password, no
  Subsonic access, no library membership, no queue of its own. It appears in
  audit trails under its name.
- **Its token opens the worker routes and nothing else**, and no other
  credential opens them. The token carries a prefix of its own, so a worker
  token pasted into a client, or an API token pasted into a worker, is refused
  by its shape before it is looked up.
- **Registration grants nothing over a library or an account.** It says that
  this program may knock. What it may do, and where, is decision 3.
- An administrator can disable a worker, rotate its token or delete it; a
  disabled worker's claims are released at once.

## Decision 3 — the worker declares, the people concerned grant

**The worker declares** what it can do when it connects (decision 9): which
job kinds it executes, and which permissions it asks for. The vocabulary is
the server's, versioned:

| capability | what it lets the worker do |
|---|---|
| `job:<kind>` | claim and execute jobs of that kind (decision 4) |
| `catalog:read` | read the catalogue and follow the event stream of a library |
| `audio:read` | stream the audio of a library's tracks, for analysis |
| `library:deliver` | hand files over into a library (decision 6) |
| `request:create` | propose jobs, as a member would (decision 7) |
| `account:history` | read an account's plays, favourites and ratings |
| `account:playlists` | keep playlists in an account (decision 8) |
| `account:queue` | replace an account's queue (decision 8) |

**The people concerned grant**, each over what is theirs:

- **A library's owner or manager** grants a worker the library capabilities —
  `catalog:read`, `audio:read`, `library:deliver`, `request:create`, and the job
  kinds it may execute there. That is the role RFC-008 decision 1 asks for to
  spend the library's disk. `library:deliver` does not replace RFC-008's
  second lock: the library must also accept uploads (`library.accepts_uploads`),
  so a library is written to only when it accepts files at all **and** its
  owner named this worker.
- **A member** grants a worker the account capabilities, for their own account
  only. No administrator and no library owner can hand a worker somebody's
  listening history or queue.

A capability is in force only when declared, granted and still held: every
route checks all three at every call, as RFC-008 re-checks its locks at every
fragment. A grant withdrawn or a membership lost stops the next call, not the
end of a transfer — and decision 6 carries that to the last file.

## Decision 4 — one job queue, typed, owned by the server

Every piece of work a worker does is a **job**: one row in `worker_job`, with an
event trail in `worker_job_event`.

- **A kind**, from the server's vocabulary. The first ones:
  - `acquire.release` — fetch one edition of a record: a MusicBrainz release,
    with its tracklist (below);
  - `acquire.recording` — fetch one recording, for a track missing from an
    album the library holds;
  - `acquire.clip` — fetch a music video for a track of the library.
  Each kind has a payload schema the server validates when the job is created;
  a worker reads it, it never writes it.
- **A library**, and **the requests behind it** (below).
- **A state**: `pending` (awaiting a decision), `queued`, `claimed`,
  `delivering`, `publishing` (decision 6, possibly blocked), then `succeeded`,
  `not_found`, `failed`, `refused`, `cancelled`, `expired` or `merged`
  (below). #503's statuses
  map onto these, `importing` becoming `delivering` then `publishing`.
- **One live job per subject**: a partial unique index on the kind, the library
  and the subject — the release, the recording, the track.

**A release job names one edition, frozen before anything is fetched.** A
standard edition and its deluxe are one release group in MusicBrainz but two
releases, with two tracklists, and a manifest can only be checked against one.

- A member asks for a release group, and may choose the edition. A request
  without one joins a live job for an edition of that group **only when there
  is exactly one**; with none, or with several, it waits, `pending`, until the
  edition is chosen.
- Choosing the edition freezes the job's release and a copy of its tracklist —
  each track's MusicBrainz identifier, its recording's, its medium and
  position, its title and length — into the payload. The worker fetches that
  edition and no other. The approval names the release and nothing more: the
  server reads it from MusicBrainz through RFC-032's client, refuses it
  (`422 edition_not_in_group`) unless MusicBrainz files it under the release
  group the request named, and freezes the tracklist MusicBrainz lists. When
  MusicBrainz cannot be asked, the approval answers `503
  musicbrainz_unavailable` and the job stays pending. The client is built
  whenever `WAVEFLOW_WORKERS` or `WAVEFLOW_MUSICBRAINZ` is on; RFC-032's pass
  still answers to the second alone. The track identifier, not the
  recording's, is what a manifest names: one edition may list a recording
  twice, never a track. Under `auto`, a job
  moves to `queued` as soon as its edition and tracklist are frozen, and not
  before; under `manual`, the approver chooses the edition when approving.
- Requests for two different editions of one group are two jobs, each with its
  tracklist; the review shows them side by side, and refusing one leaves the
  other.
- **A request is a wish, a job one acquisition, and one acquisition may serve
  several wishes.** A job that named no edition, approved with an edition
  another live job of the same library and kind already fetches, does not fail
  on the edition taken: its standing requests move to that job, which keeps
  its state, attempts and lease — and is approved with this edition if it was
  still pending itself — and the job ends `merged`, naming the job they went
  to. A member already standing on that job keeps that request, and the other
  is withdrawn, so nobody stands twice on one job. Requests keep their
  identifiers, authors and dates, both trails say what moved, and it all
  happens in the approval's transaction. Two jobs under different release
  groups are never merged: one of them named the wrong group.

**A request is not the job.** What a member asks for is a row of its own in
`worker_request`: who, what, when, and its own state. Two members asking for the
same record make two requests attached to one job, and each follows the job
through their own request. A worker's proposal (decision 7) is a request too,
attributed to the worker.

- A member **withdraws their request**, never the job. A job left with no
  request before it is claimed is cancelled; once claimed, it runs on for the
  library, and only an owner or a manager can stop it.
- An owner or a manager **decides the job** — approve, refuse, cancel — and
  every request attached to it reads the outcome.

**Every library decides, kind by kind, what happens to a new job**: `off` (the
kind cannot be asked for here), `manual` (an owner or a manager approves each
job) or `auto` (queued at once). Every kind starts `off`. A job a worker
proposed is never queued on its own unless its library's policy for that kind
is `auto`, and the review shows which worker proposed it and why.

## Decision 5 — claim, lease, heartbeat, report

The worker pulls, as in #503, with the edges made exact.

- **Claim** — `POST /api/v2/worker/jobs/claim` with the kinds it wants now and
  how many. It answers jobs of those kinds, in libraries that granted them,
  oldest first, each with an **attempt** identifier and a lease. A job of a
  kind that ends in a delivery (decision 6), as every `acquire.*` kind does,
  is answered only to a worker that could make that delivery: one that
  declares `library:deliver` and that the library grants it, in a library
  that accepts uploads. A worker granted the kind alone is never handed such
  a job, so it cannot take it from a worker that could finish it, nor wear
  out its three attempts. The delivery checks the same things again, since a
  grant can be withdrawn while an attempt runs. With nothing to hand out, the
  call waits up to thirty seconds before answering empty, so an idle worker
  does not poll in a loop.
- **Heartbeat** — every half lease, carrying progress: a fraction or bytes, and
  a phase from a fixed vocabulary (`searching`, `downloading`, `converting`,
  `delivering`). It extends the lease. Progress lives on the job row; only a
  change of phase is written to the event trail.
- **Report** — the end of the attempt: `succeeded`, `not_found` or `failed`,
  with an error code from a fixed vocabulary (`unavailable`,
  `quality_unavailable`, `rejected_content`, `timed_out`, `internal`) and a
  free detail bounded in length, stored as text and shown escaped.
- **The attempt is the key.** Heartbeats and reports name it, so a worker whose
  lease expired and whose job was claimed again cannot write over the new
  attempt: its calls answer `409` and it drops the job. A report repeated with
  the same attempt answers what the first did. The attempt is the key of
  everything it does, decision 6's uploads included.
- **A lease that runs out** puts the job back in the queue for another attempt,
  in the transaction that ends the old one: its open sessions are closed, their
  reservations returned, and its fragments and staged files deleted, so the
  next attempt starts from nothing. After three attempts the job ends
  `expired`. A cancelled or refused job answers the next heartbeat with `410`,
  and the worker stops.

**Bounded from the first version**, on every path into the queue and not only
the radar's (decision 7):

- **live requests per member** in a library, twenty by default;
- **jobs a worker holds at once**, four by default and set per worker at
  registration: a claim past it answers nothing;
- **the length of one attempt**: heartbeats renew the lease, but an attempt
  still running after six hours by default ends `failed` with `timed_out`,
  the limit set per kind;
- **the volume delivered per job**, a ceiling per kind — ten gibibytes for a
  release, one for a recording, four for a clip by default. Opening a session
  reserves its announced size against the ceiling, counting the attempt's
  staged files **and** the reservations of its other open sessions, under the
  writer gate, so two uploads running at once share one ceiling rather than
  each passing it alone. RFC-008's own quota applies on top and does not move.

## Decision 6 — files arrive through RFC-008, never through a path

A worker never learns where a library lives on disk, and never writes there.
It hands each file over through RFC-008's machinery — the hash before the
bytes, the fragments, the quota, the extension set, the file named by the
server by its hash inside the directory it owns (RFC-008 decision 5) — with
two changes: a session belongs to an attempt, and a job's files are published
together.

**A session belongs to the attempt.** `POST /api/v2/worker/jobs/{id}/uploads`
opens a receiving session bound to the worker, the job, the attempt and the
library. Opening it, every fragment and the end of every file re-check, as
RFC-008 decision 1 does at every step:

- the worker is enabled, and its token is the current one;
- the attempt still holds the job's lease, and the job is neither cancelled nor
  refused;
- the library still grants `library:deliver` and the job's kind, and still
  accepts uploads.

**The fragments travel under `/api/v2/worker/` too.** A worker token opens
the worker routes and nothing else, and no other credential opens them
(decision 2); RFC-008's member routes under `/api/v2/uploads/` refuse it
before any lookup, as every other route does. So the session that
`POST /api/v2/worker/jobs/{id}/uploads` opens is read, fed and ended through
routes of the same shape as RFC-008's, under the worker prefix:
`GET /api/v2/worker/uploads/{session_id}` for its state,
`PUT …/{session_id}/chunks/{index}` for a fragment and
`POST …/{session_id}/commit` for the end of the file. They answer only the
worker the session is bound to — another worker's session, a member's, or
one that is gone all answer `404` alike — and each call re-checks the list
above. The machinery behind them is RFC-008's; only the door differs, so a
credential never crosses from one surface to the other.

Any of them failing refuses the call. And the event that makes one fail — a
cancellation, a refusal, a grant withdrawn, a token rotated, a worker disabled,
a lease lost to another attempt — closes that attempt's open sessions at once,
deletes their fragments and returns their reservations, without waiting for the
worker to call again. Closing is immediate: a session is over the moment its
attempt is no longer the job's, or the library no longer grants the worker
`library:deliver` — which ends no attempt when the job's kind stays granted,
but closes its sessions all the same — and every call checks that first; the
next attempt's ceiling counts none of it. The library's path does not move
while a worker's files wait in it, and a library deleted takes them with it. Its file is deleted right after the
write that ended the attempt, in the background, and every fifteen seconds
the job sweep deletes whatever is left — the row stays until the file is gone,
since the row is what remembers it, so RFC-008's quota counts a file exactly as
long as it occupies the disk. The same holds for decision 7's audio tickets: a ticket
names the worker and the library, and redeeming it re-checks the grant as a
member's ticket re-checks membership.

**Files are staged, then published together.** For a member, RFC-008 publishes
one track per commit. For a job that is the wrong unit: a worker stopping after
four tracks of twelve would leave four of them in the library.

- **A whole file stays staged.** Once its hash checks, it stays in the working
  area under a name no walk indexes, as fragments already do (RFC-008 decision
  6), and is read there as RFC-008's commit reads a file, the chapter guard
  included. What cannot be read is refused then, not at publication. The name
  is `.waveflow-managed/.delivery/<session>.<extension>`: the folder's leading
  dot keeps every walk out, and the extension lets the file be read as a scan
  would read it. An attempt opens at most one session per track of its
  edition.
- **The worker reports `succeeded` with a manifest**: the staged files and, for
  a release, the track of the release each one is.
- **The server checks the manifest** against the frozen payload: every file was
  staged by this attempt and is listed once; for a release, each names a track
  of the frozen tracklist by its MusicBrainz identifier, no track twice, and at
  least one track. A file whose bytes the library already holds — RFC-008's
  `present` at negotiation — is listed as present rather than staged, and the
  job records the existing track.
- **A partial delivery is a success that says so.** A manifest naming fewer
  tracks than the tracklist is accepted, and the job carries how many tracks it
  delivered out of how many the edition has. The API answers it on the job and
  on every request attached to it, and the web client shows "4 of 12,
  incomplete" with the missing tracks named — whatever the publication itself
  did. Completeness is a property of the result, not of the publication.

**Entering `publishing` is the point of decision.** It is one transaction, under
the writer gate, that re-checks everything a session re-checks — the worker
enabled and its token current, the attempt holding the lease, the job neither
cancelled nor refused, the grants and the library's flag in place — then
records the accepted manifest, reserves the final path of every file in it, and
moves the job to `publishing`. Revocations take the same gate, so the two are
ordered, and each order has one outcome:

- **revocation first**: the transaction finds it and refuses; the job ends as
  the revocation says, the staged files are deleted, nothing was visible;
- **publication first**: the manifest is accepted and the server finishes
  exactly that manifest, through a restart if need be. A revocation that comes
  after stops later attempts and later jobs; it does not take back files the
  library had already accepted. Removing them is a manager's ordinary action on
  the tracks.

**`publishing` is the point of no return for the worker.** Before it, the
attempt owns the files and anything that ends the attempt discards them. From
it, the server does: the lease no longer applies, a heartbeat answers `409`,
the lease sweep never puts a `publishing` job back in the queue, and no cleanup
of an ending attempt touches its files. A report repeating exactly the accepted
manifest — a worker that lost the answer — gets the original acknowledgement
back, as decision 5 promises; a different report, or one from a stale attempt,
answers `409`. Only the
publication itself, or a manager's action on a blocked one (below), moves the
job on.

**The server publishes, and nothing shows until it is done.**

- every file of the manifest is renamed to its reserved path;
- **the scan skips a reserved path.** It checks the reservations where it
  writes, under the writer gate, not where it walks: a scan that met a renamed
  file before the transaction leaves it alone, whenever its walk began;
- **one SQLite transaction** then creates every track, writes their library
  events, records them on the job, releases the reservations and marks the job
  `succeeded`. The tracks, their events and the success appear together or not
  at all. The server marks success, never the worker. No scan is queued and no
  administrator token is needed, which #503 needed for both;
- **a server stopped in the middle** finds the job `publishing` at boot, with
  its reservations still held, renames what was not yet renamed, and runs the
  transaction. Nothing of the job was visible before it, and its tracks appear
  once.

**A final path already occupied is a case, not an accident.** The final name
is the file's hash with its extension (RFC-008 decision 5), so a file already
there under that name normally holds the same bytes — a member uploaded the
same file between the manifest and the publication, or a previous run of this
publication got that far. The server never overwrites and never deletes a file
it did not stage:

- **the same bytes**, checked by hashing the file in place: it is reused. The
  staged copy is deleted, and the track already made of it, or made now, is
  recorded on the job. No second track appears;
- **other bytes, or a rename that fails** — a full disk, a permission, a
  directory gone: the publication stops where it is and the job stays
  `publishing`, marked **blocked** with the reason. Nothing of it is visible;
  its reservations and staged files are kept. It is tried again at the next
  boot, and an owner or a manager can retry it, or abandon it — which deletes
  the files it staged and renamed, and only those, and ends the job
  `failed`.

**A job that ends otherwise** — `not_found`, `failed`, `expired`, `cancelled`,
`refused` — deletes what its attempts staged. None of it was ever visible.

These conformance scenarios hold it down, with the delivery contract:

- publication interrupted after the fourth of twelve renames, a scan run, the
  server restarted: no new track before the transaction, then the twelve, once;
- a grant withdrawn, and a lease expired, on either side of **the transaction
  that enters `publishing`** — not of the worker's HTTP call: before it,
  nothing appears and the staged files are gone; after it, the whole manifest
  appears and nothing is requeued or cleaned;
- an attempt expired, replaced or revoked in the middle of an upload: it
  publishes no file;
- a final path already holding the same bytes, uploaded through RFC-008 in the
  meantime: the file is reused and one track exists;
- a rename that cannot be done: the job is blocked, nothing is visible, nothing
  that existed before is overwritten or deleted, and a retry once the cause is
  gone publishes the whole manifest.

**A clip is received too, for `acquire.clip` only.** RFC-029 left receiving a
clip open until someone asked; this is the ask. The clip is staged and
published like any job's file, against the track the job names, stored by the
server beside its received tracks, and linked in RFC-029's clip table with its
origin recorded. A clip the operator placed beside the track on disk wins over
a received one. The size and quota
rules are RFC-008's, with a ceiling of their own for video, set by the
operator.

## Decision 7 — what a worker reads, and what it proposes

**With `catalog:read`**, a worker reads the libraries that granted it, through
routes under `/api/v2/worker/` that reuse the native projections: artists,
albums and tracks with their MusicBrainz identifiers, durations, and whether a
track has a clip. It follows each library's event stream (RFC-007) with a
cursor of its own, so a release radar or a clip finder reacts to what a scan
added instead of reading the whole catalogue again.

**With `audio:read`**, it streams a granted library's tracks through stream
tickets bound to the worker, for analysis. Nothing it computes is written back
into the catalogue by this RFC ([what is still open](#what-is-still-open)).

**With `request:create`**, it proposes jobs into the queue of decision 4 — a
release radar proposing a new album, a gap finder proposing a missing track —
with a short reason the review shows. A proposal follows the library's policy
for its kind and counts against the worker's own hourly budget, so a broken
radar cannot fill a library's queue.

## Decision 8 — what a worker does in an account

Only with the member's grant, only in that member's account, and only through
the domain services the native API already uses.

- **`account:history`** reads the account's plays, favourites and ratings.
- **`account:playlists`** creates playlists in the account and rewrites the ones
  it created, which are marked with the worker's name. The member can detach
  one: it becomes an ordinary playlist and the worker stops touching it.
- **`account:queue`** reads the account's queue with its **revision**, and
  writes only what comes after the track playing, on condition that the
  revision has not moved: a write names the revision it read and is answered
  `412` when the member or a client changed the queue in between, after which
  the worker reads again and recomputes. It never removes or reorders what has
  played or is playing, and every client reads the queue where it already does.
  The queue gains a revision counter for this, which the native route also
  returns and accepts; a client that sends none keeps today's behaviour.

An assistant choosing the next tracks by mood needs `account:queue` and, from
the library, `catalog:read` or `audio:read`. `account:history` is optional, for
one that also learns from what the member plays.

**The account capabilities are an extension of the protocol**, `accounts`,
versioned apart (decision 9), so the core can be frozen without them.

**This is not a jukebox.** RFC-026 stands: the worker plays nothing, owns no
output and drives no device. It edits the queue a member's own client plays.

## Decision 9 — versioned, and discoverable

- **The first call is `POST /api/v2/worker/hello`**: the protocol version, the
  worker's software and version, the capabilities it declares. The server
  answers the range of protocol versions it speaks, the capabilities it
  recognises and the ones granted, library by library and account by account. A
  capability it does not know is ignored and named in the answer, never an
  error, so a newer worker still runs against an older server.
- **The protocol is version 1, and it starts as a draft** (`1-draft`), which a
  release may still change. It is settled in two steps. The **delivery
  contract** is declared settled once the conformance suite proves what
  everything else rests on — **an attempt that expired, was replaced or was
  revoked cannot publish a single file**, even one whose upload it had begun —
  with decision 6's scenarios. The **whole core** — hello, grants, jobs,
  requests, delivery, reading, events and proposals — is frozen once reading
  and proposing have passed the suite too. Once frozen, adding a job kind, a
  capability, a field or an error code keeps the version; removing or changing
  one bumps it, and the server keeps the previous version for a release.
  Extensions, such as `accounts`, carry versions of their own.
- **Clients see what is available**: `GET /api/v2/capabilities` lists, per
  library the caller belongs to, the job kinds a member may ask for there — a
  kind whose policy is not `off`, which some granted worker declared — and
  whether such a worker was seen in the last five minutes. The app offers
  "Request" only where it can be honoured, and says when no worker is online
  rather than letting a request wait unexplained.
- **A conformance suite** lives with the server: a fake worker in the
  integration tests that runs every route of the contract, so the contract is
  what the tests say and a worker author can run the same scenarios.

## Decision 10 — off by default, and what the operator owns

- `WAVEFLOW_WORKERS`, `false` by default. Off, the worker routes answer `404`
  and the request screens are not shown. Every job kind starts `off` in every
  library even once it is on.
- **The operator owns what a worker does outside the server**: its sources, its
  credentials, its traffic, and the rights to what it fetches. The server knows
  no source and no indexer; the contract names a record, never where it comes
  from. The guides say so plainly.
- **What a worker learns**, listed in the privacy guide: the catalogue of the
  libraries that granted it, the jobs it claims (the record and who asked, by
  account id), and, for members who granted it, their history and queue. Never
  a bearer token, a password or a filesystem path.
- **Everything is audited**: registrations, grants and their withdrawal,
  decisions on jobs, and every job's transitions, with the worker or the account
  that caused each one.

## The surface

**For workers** (worker token):

- `POST /api/v2/worker/hello`
- `POST /api/v2/worker/jobs/claim`
- `POST /api/v2/worker/jobs/{id}/heartbeat`, `/report`, `/uploads`
- `GET /api/v2/worker/uploads/{session_id}`, `PUT …/chunks/{index}`,
  `POST …/commit` — a delivery session's state, fragments and end (decision 6)
- `POST /api/v2/worker/jobs` — propose a job
- `GET /api/v2/worker/libraries`, `/libraries/{id}/artists|albums|tracks`,
  `/libraries/{id}/events`, `/tracks/{id}/stream-ticket`
- `GET /api/v2/worker/accounts/{id}/history`, `GET|PUT …/queue`,
  `GET|POST|PUT|DELETE …/playlists`

**For administrators**: `GET|POST /api/v2/admin/workers`,
`PATCH|DELETE /api/v2/admin/workers/{id}`, `POST …/{id}/token`.

**For library owners and managers**: `GET|PUT
/api/v2/libraries/{id}/workers/{worker_id}` (the grant),
`GET|PUT /api/v2/libraries/{id}/job-policies`, and
`GET /api/v2/libraries/{id}/jobs` with `POST …/{job_id}/approve|refuse|cancel`,
and `POST …/{job_id}/publication/retry|abandon` for a blocked publication.

**For members**: `GET /api/v2/catalog-search/releases` and
`/catalog-search/releases/{mbid}` (the server's MusicBrainz search), `POST
/api/v2/requests`, `GET /api/v2/requests` (their own, each with its job),
`DELETE /api/v2/requests/{id}` (withdraw), and `GET|PUT|DELETE
/api/v2/account/workers/{worker_id}` (their grant).

Every route is in the OpenAPI document. The Subsonic façade does not change.

## What this RFC changes elsewhere

- **RFC-008** — a receiving session may be opened by a worker for a job, under
  decision 3's grant in place of a member's role, the library's flag still
  required; a job's files are staged and published together (decision 6).
- **The queue** — a revision counter, returned by `GET /api/v2/queue` and
  checked by `PUT` when sent (decision 8).
- **RFC-029** — a clip may be received, for a job, as decision 6 says; the clip
  table records each link's origin.
- **RFC-032** — its MusicBrainz client also serves the catalogue search, so its
  first step lands before this RFC's request screens.
- **#503** — its queue becomes jobs of kind `acquire.release`, keyed by the
  release its approver froze rather than by the release group; its worker routes
  become decision 5's; the routes the server called on the worker, the worker
  URL and the library root go; its document needs another number. Its reference
  worker becomes the reference implementation of this contract, once adapted.
- **The guides** — operations (registering a worker, granting it, the
  policies), privacy (decision 10), the API guide, and a worker author's guide
  with the conformance suite.

## The order of the work

Each step is one pull request and leaves the server working.

1. **The registry**: `WAVEFLOW_WORKERS`, the worker table and tokens,
   `hello`, the administrator's routes and page.
2. **Grants and the queue**: the library grants of decision 3, which a claim
   already depends on; jobs, requests and their trail; the kind
   `acquire.release` under manual approval only, with its edition frozen at
   approval; the bounds of decision 5; claim, heartbeat and report; and the
   conformance suite's first scenarios. A worker can run a job end to end
   except for handing a file over. The server cannot yet check that an
   edition belongs to the release group a member names: it takes both from
   the request and the approval.
3. **Delivery**, in two pull requests, each leaving the server working:
   - **3a.** Before anything is delivered, the server checks for itself that
     an approved edition belongs to the job's release group, through RFC-032's
     client, whatever client called — no file reaches a library on an edition
     and a group that only a client vouched for. The approval names the
     release, and the server freezes the tracklist MusicBrainz lists. Then
     sessions bound to the attempt, the shared ceiling, staging, and what
     clears an ended attempt's files. A worker can stage files; `succeeded`
     still answers `delivery_unavailable`.
   - **3b.** The manifest, the point of decision, reserved paths, publication
     and its replay at boot, a blocked publication's retry and abandon, and
     decision 6's scenarios — after which the delivery contract is declared
     settled. The reference worker of the suite imports test files: the
     standard is proven without `yt-dlp` or BitTorrent. The `auto` policy is
     offered from here.
4. **The request screens**: the catalogue search through RFC-032's client, and
   the web client's request, follow-up and approval screens — where #503's web
   work belongs.

Then three uses, each its own pull request and none needed by the others:

5. **A release radar**: `catalog:read`, the worker's event stream,
   `request:create`, `acquire.recording`. Once this passes the suite, the
   whole core of protocol 1 is frozen.
6. **Clips**: `acquire.clip` and received clips.
7. **An assistant arranging a queue**: the `accounts` extension — the member's
   grants, the queue's revision, `account:queue`, `account:playlists`,
   `account:history` — and `audio:read`.

## What is still open

- **Where received files live.** Hash names keep the server out of the
  operator's tree and make moving a file meaningless, which RFC-008 decision 5
  argued. An album fetched by a worker then reads as a directory of hashes on
  disk. A readable export, or a second layout for received albums, is a
  question of its own.
- **Writing back what a worker computes.** A mood, a tempo, a key from an
  analysis worker would be worth showing and sorting by. That is a new kind of
  catalogue data, with its own precedence against tags and corrections, and is
  left to an RFC that has a worker asking for it.
- **Telling a client the queue changed now.** A client re-reads its queue where
  it already does; an assistant steering an evening would like the client to
  hear about it at once. Whether the queue joins the account's sync stream is
  for step 7 to settle.
- **Several workers of one kind.** Claims are oldest first, whoever asks. A
  worker preferred for a library, or one kept as a fallback, is not modelled.
- **One worker, several servers.** Nothing here prevents it — a worker holds one
  token per server — and nothing here helps it either.
