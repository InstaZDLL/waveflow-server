# RFC-035 — Podcast episodes downloaded for an account that is not a manager

- **Status**: Proposed
- **Implemented by**: [#577](https://github.com/InstaZDLL/waveflow-server/pull/577)
  (the server: decisions 1 to 8 and 10). The web client of decision 9 is not
  written yet. The *Status* field above never flips in this project; this
  line is the one that says what is running.
- **Date**: 2026-12-24
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-025](RFC-025-smart-playlists-and-podcasts.md) (podcasts:
  the switch, the instance's quota, the download itself; decisions 8 and 11
  are amended here) and [RFC-034](RFC-034-podcast-directory.md) (the
  subscription opened to every account, which is what makes this one needed)
- **Answers**: [#571](https://github.com/InstaZDLL/waveflow-server/issues/571)

## Problem

RFC-034 lets every account subscribe to a show from the podcast directory. An
episode is played from the server's copy, and a copy is made only when a
manager asks (RFC-025 decision 11). So an account that is not a manager can
find a show, follow it, and play nothing of it until an administrator
downloads episodes. RFC-034 says so and has the web client announce it; it
does not solve it.

Six things were decided on 2026-12-24, four the issue left open and two a
review of this document raised, and this RFC is written around them:

- **every enabled account may ask** for an episode to be downloaded, not a
  role an administrator grants;
- **a full quota refuses**: nothing is ever deleted to make room;
- **an episode an account asked for is removed by that account or by a
  manager**;
- **Subsonic is unchanged**;
- **a listener downloads from a show the directory knows, never from a feed a
  manager pasted**;
- **a manager's download goes ahead of listeners'**, in this RFC and not
  later.

In this document a **manager** is an account `can_manage_podcasts` holds for,
an enabled administrator while podcasts are on, and a **listener** is any
other enabled account.

## Decision 1 — the same download, asked by anybody

`POST /api/v2/podcast-episodes/{episode_id}/download` is opened to every
signed-in account while podcasts are on. What it starts is the download
RFC-025 describes, unchanged: one at a time for the instance, into a staging
file, bounded, hashed, recognised from its first bytes, under the address
rules every feed and enclosure is held to. Nothing is relayed (decision 7).

- **An episode that is stored, or being downloaded, answers `202` and costs
  nothing**, whoever asks: no count is read and none is spent. A listener
  whose hour is spent can still press the button on an episode somebody else
  already had fetched.
- **An episode a manager deleted stays deleted for a listener.** RFC-025 lets
  a manager fetch a `deleted` episode again; a listener asking for one is
  answered `404`, as for an episode that does not exist. A manager removed it
  on purpose, and a listener must not be the way it comes back.
- **Only from a channel the directory knows.** A listener may ask for an
  episode of a channel that carries a directory id
  (`podcast_channel.directory_id`, RFC-034 decision 7), and of no other. A
  feed a manager pasted may be a private one — Patreon, Supercast, Substack,
  which RFC-025 decision 8 names — paid for by one person and carrying that
  person's token; its manager chose which of its episodes the instance
  stores, and that stays the manager's choice. A listener asking for an
  episode of such a channel is answered `404`, as today, so **an instance
  that exists changes in nothing for the channels it already follows**. A
  show of the directory is public by what it is. A pasted channel becomes one
  the directory knows the way RFC-034 already has it: when somebody
  subscribes to that show from the directory and the feeds are the same.
- With podcasts off the route answers what it answers today.

## Decision 2 — an episode remembers who asked, and as what

Three new nullable columns on `podcast_episode`, written when a download is
queued and cleared together whenever the episode goes back to `new` — given
back (decision 5), or found `downloading` at boot, where RFC-025 already
returns it to `new`:

- `requested_by`, the account, `ON DELETE SET NULL`;
- `requested_as`, `manager` or `listener`: what the account was **when it
  asked**, written once and never worked out again from its role. This is the
  rule RFC-034 gave a channel's origin, for the same reason: `requested_by`
  goes to `NULL` with its account, and a promotion or a demotion must move no
  episode from one count to the other;
- `download_id`, a UUID drawn for **this attempt**.

**A download answers for its own attempt and no other.** Today the write that
ends a download looks for the episode by its id and `status='downloading'`.
Once a copy can be given back that is not enough: an account asks, gives the
episode back, another account asks for it, and the first download, still
running, would find the episode `downloading` and record its file under the
second account's name and share. So every write a download makes — stored or
failed — also names its `download_id`, and one that matches nothing has lost
its episode: it removes what it wrote and records nothing. Three things
follow, and each has a test:

- a download reads its `download_id` again **once it holds the turn and
  before it reaches out**; an attempt given back while it waited makes no
  request at all;
- the staging file is named after the attempt, not the episode, so an old
  attempt that cleans up cannot remove the file a new one is writing;
- an old attempt that finishes after a new one stored its file does not
  unlink that file: the final name is the episode's, so it removes its own
  staging file and nothing else;
- **the staging file takes its final name only for the attempt the episode
  still names.** Today the file is renamed and the database written after;
  here the `download_id` is read under the writer gate first, the rename and
  the write that marks the episode `completed` are made under that same
  gate, and a write that fails takes the file away again. An attempt that
  lost its episode never puts a file under the episode's name.

Every episode stored today was asked for by a manager, and the migration says
so. A manager who asks again for an episode in `error` takes it over: the
episode is then a manager's.

An episode's item gains three fields for the caller, and never the asker's
identity: which account asked for what is not shown to another account.

- `requested_by_me`;
- `can_download` and `can_remove_download`, **worked out by the server** from
  the rules of decisions 1, 3 and 5. A client shows its buttons from these two
  and re-derives nothing: `requested_by_me` alone would mislead it, since an
  administrator who had an episode downloaded and was then demoted still
  asked for it and may no longer remove it. `can_download` says the caller is
  allowed to ask, not that the request will pass its counts.

## Decision 3 — what a listener may spend

A manager is held to the instance's bounds alone, as today. A listener is held
to these as well.

| Bound | Default | Setting |
|---|---|---|
| Bytes stored for one account | 2 GiB | `WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES` |
| Bytes stored for all listeners together | 10 GiB | `WAVEFLOW_PODCAST_LISTENERS_QUOTA_BYTES` |
| Downloads one account starts in an hour | 10 | fixed |
| Episodes one account has waiting or running | 2 | fixed |
| Episodes all listeners have waiting or running | 10 | fixed |

- **Both settings are bytes of episodes in `completed` whose `requested_as` is
  `listener`**: the first those of one `requested_by`, the second all of them,
  the ones whose account is gone included. Neither is a reservation: both are
  inside `WAVEFLOW_PODCAST_QUOTA_BYTES`, read above it as that quota, and a
  manager's episodes can still fill the instance before any listener asks.
- **Either setting at zero closes this RFC.** The route then answers a
  listener `404` as it does today, `downloads.allowed` is false and the web
  client shows no button. `WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES=0` is the
  operator's switch; a listeners' share of zero leaves nothing to spend and
  is read as the same thing rather than as a share that is always full.
  Copies listeners already had stored stay, play, and can be given back.
- **The size of an episode is not known before it is fetched**, and a feed's
  `length` is a claim. So the bound is applied where RFC-025 applies the
  quota, on the bytes as they arrive: the ceiling of a listener's download is
  the smallest of the episode ceiling and what is left of the instance's
  quota, of the listeners' share and of the account's. Because one download
  runs at a time, what is left is read against everything that is on disk and
  nothing half written. A download stopped by one of the two shares fails as
  `share_exceeded`, a new word in the fixed vocabulary of `error_code`; one
  stopped by the instance's quota stays `quota_exceeded`.
- **A share already spent is refused before anything is queued**: `409
  podcast_download_share_full` for the account's, `409
  podcast_downloads_share_full` for the listeners'. Nothing is fetched to find
  out what was known.
- **The hour and the two counts of waiting episodes are refused the same
  way**: `429 podcast_downloads_hour_spent` with `Retry-After`, `429
  podcast_downloads_busy` for either count. The hour is kept in memory, as
  RFC-034 keeps an account's attempts, and counts a download that was queued
  whatever became of it: one that fails has still made the server reach out.
  The counts of waiting episodes are read in the database, inside the write
  that queues, under the writer gate, so that two requests sent at once do not
  both pass a count made before either wrote.
- **The order of the answers**, for a listener: this RFC closed by a setting
  at zero (`404`), a channel the directory does not know (`404`), an episode
  that does not exist or is deleted (`404`), one stored or running (`202`),
  the shares (`409`), the counts (`429`), the hour (`429`). So the `202` of
  decision 1 is promised where a listener may ask at all: with the setting at
  zero, or on a pasted channel, a listener is answered `404` for a stored
  episode as for any other, which is what it is answered today. An hour is
  spent only by a request that queued.

One download still runs at a time, and may take
`WAVEFLOW_PODCAST_DOWNLOAD_TIMEOUT_SECS`, thirty minutes by default. Who goes
next is decision 10.

## Decision 4 — a full quota refuses

When the instance's quota, the listeners' share or the account's is spent, the
download is refused or fails, as above, and **nothing is removed to make
room**. No episode leaves the disk unless an account asked for exactly that.
Evicting the oldest episode nobody listens to was the alternative; it is a
deletion the server would decide alone, on a guess about who still wants
what, and it was not chosen.

## Decision 5 — removing the copy, which is not deleting the episode

`DELETE /api/v2/podcast-episodes/{episode_id}` stays the managers', and stays
what RFC-025 made it: the file goes and the episode is marked `deleted`, for
everybody and for good. A listener must not have that, or any account could
empty a show's list for all the others.

A new route gives back the bytes and nothing else:
`DELETE /api/v2/podcast-episodes/{episode_id}/download`.

- The file is removed and the episode goes back to `new`, its `requested_by`,
  `requested_as` and `download_id` cleared. It stays in the list, and anybody
  may ask for it again under their own bounds.
- **It is allowed to the listener who asked, for an episode it asked for as a
  listener, and to every manager for any episode.** Any other account is
  answered `404`, as for an episode that does not exist.
- **What it does depends on where the episode is, and on nothing else:**

  | Status | Giving the copy back |
  |---|---|
  | `new` | `404`: there is nothing to give back |
  | `downloading` | the attempt is abandoned, the episode is `new` |
  | `completed` | the file is removed, the episode is `new` |
  | `error` | the error is cleared, the episode is `new` |
  | `deleted` | `404`, for a manager too |

  **`deleted` never comes back through this route.** A manager's deletion is
  final for everybody; the only way an episode leaves `deleted` is the one
  RFC-025 gave, a manager asking for it to be downloaded again.
- **Who may, and the change, are one write.** The status, `requested_by` and
  `requested_as` are read inside the transaction that changes them, under the
  writer gate: a permission checked before and a status changed after would
  let an episode a manager deleted in between be set back to `new`.
- An episode being downloaded can be given back: its attempt no longer
  matches (decision 2), so what it was writing is removed and nothing of it
  is recorded. **The download itself is stopped**: while the bytes arrive it
  asks every second whether its episode still names it, and gives up the
  turn when it does not. Left to run, it would hold the one turn for up to
  the download timeout, ahead of every manager, for bytes nobody keeps; and
  an account asking and giving back in turns would have more downloads
  running than the two it is allowed.
- **A manager's deletion clears them too.** `DELETE
  /podcast-episodes/{id}` also empties `requested_by`, `requested_as` and
  `download_id`, so a deleted episode belongs to nobody and counts against no
  share.
- **The bytes are given back only if the file is gone.** Today a deletion
  forgets the file in the database and then ignores an unlink that fails, and
  boot sweeps staging files only: a copy could stay on disk, counted by
  nobody and named by nothing. From here a share is what an account is held
  to, so the file is **set aside before the write is committed and removed
  after it**, by this route and by a manager's deletion alike: when it will
  not move the request answers `503`, nothing is changed, and the episode
  stays stored and counted, to be asked again; and a write that fails has its
  file put back under its name, so that the database and the folder never
  disagree for longer than one hold of the writer gate.
- **A start sweeps what belongs to nothing, and nothing else.** A staging
  file, and a file named after an episode that no longer exists — which a
  removed channel whose files would not go leaves — are removed when the
  server starts, and one that will not go is logged. **The file of an
  episode that still exists is never removed there, and a stored episode
  whose file is not there is not reset.** The folder and the database can
  disagree for a reason that passes: a disk not mounted for one start. A
  sweep that trusted the database then would have every episode forgotten,
  or, the disk back, delete the only copy of an episode its feed no longer
  carries. A stored episode with no file — which a write that failed and
  could not put its file back also leaves — is fetched again by whoever asks
  for its download, and that download writes over whatever file it finds:
  that request is the one case where a stored episode does not answer `202`
  and cost nothing, its `can_download` says so, and its old bytes are not
  held against it.
- **A file is found by the episode's id, with or without the row.** A file
  set aside carries its own name, so a start that finds one beside a row
  still saying `completed` — the last process died before its commit — puts
  it back, and removes it otherwise. And giving a copy back or deleting an
  episode removes every file named after that episode: a row can have
  forgotten a file that exists, when a fetch asked for while the disk was
  away failed, and the sweep, which spares the file of an episode that
  exists, would keep it for ever.
- **A command line reconciles nothing.** Resetting the episodes left
  `downloading` and sweeping the folder belong to a server that starts.
  `database backup`, or any other command, may run beside a server whose
  downloads are alive, and would take them from under it. The sweep and the
  list it reads are inside one write transaction all the same, so that a
  second server started by mistake on the same data is kept by the
  database's write lock from taking a file a download named an instant ago.
- **An episode whose account is gone** counts against the listeners' share
  and no account's, and only a manager can remove its copy.
- Other accounts may be listening to it. The copy was one account's to spend
  and is that account's to take back; a stream in progress ends as it does
  when a manager deletes.

## Decision 6 — Subsonic is unchanged

`podcastRole` stays the administrators' predicate, and
`downloadPodcastEpisode` and `deletePodcastEpisode` stay held to it: a
listener's Subsonic client is refused as it is today, whatever its account
could do through `/api/v2`. The contract is frozen, and the clients validated
against it read `podcastRole` to decide what to show.

**The check moves, and a test holds it where it lands.** Today the façade
checks nothing: it calls the service, and the service refuses whoever is not
a manager. This RFC opens that very service method. So the façade asks
`can_manage_podcasts` itself before it calls the service the native route
calls — the two surfaces still share one download — and a test of the
Subsonic target has a listener call both methods, on an episode it could
download natively, and be refused. Without that test the façade would open
with the service and nothing would say so.

`getPodcasts` reports an episode a listener had downloaded exactly as one a
manager did: `status` and `streamId` say nothing of who asked. A Subsonic
client plays it.

## Decision 7 — not storing was the alternative, and is not chosen

Playing an episode through the server without keeping it would remove the
question of disk. RFC-025 decision 11 already refused it and its reasons
stand: every listen becomes an outbound request at a listener's moment,
ranges have to be forwarded to a host the server does not control, the fetch
rules have to hold under a seeking player, and a stream outlives the request
timeout. An episode is downloaded or it is not played.

## Decision 8 — the routes

Under `/api/v2`:

| Route | Who | Answers |
|---|---|---|
| `POST /podcast-episodes/{id}/download` | every account | `202`; the refusals of decision 3; `404` |
| `DELETE /podcast-episodes/{id}/download` | the asker, a manager | `204`; `404` |
| `DELETE /podcast-episodes/{id}` | a manager | unchanged |
| `GET /podcasts` | every account | gains `downloads` |

`GET /podcasts` gains, for the caller, what its buttons need:
`downloads: { allowed, used_bytes, limit_bytes }`. For a manager `allowed` is
true and the two figures are absent, since no share holds it; for a listener
they are its own share and what it has spent of it, and `allowed` is false
when the setting is zero. The listeners' share together is not reported: it
would tell one account what the others stored.

An episode's item gains `requested_by_me`, `can_download` and
`can_remove_download` (decision 2), wherever an episode is answered.

The OpenAPI document and the native guide carry both routes, the new fields,
the new refusals and `share_exceeded`. The release notes say what changes for
an instance that exists: every account may now have episodes of the
directory's shows downloaded, within its share, and nothing changes for a
channel added by its feed address.

## Decision 9 — the web client

- An episode shows **Download** when its `can_download` is true and **Remove
  the download** when its `can_remove_download` is; the client works neither
  out. A manager keeps **Delete** beside them.
- A listener sees its share where the episodes are listed: how much is used
  of how much.
- Each refusal of decision 3 has a sentence of its own, and `share_exceeded`
  one beside the other error codes of an episode.
- The sentence RFC-034 put in the Discover view, that a show cannot be
  listened to until a manager downloads its episodes, is said only when
  `downloads.allowed` is false.
- Nine locales, as everywhere.

## Decision 10 — one download at a time, and a manager's goes first

Ten episodes of listeners, thirty minutes each, could stand ahead of an
administrator's for five hours. A second download running beside the first
would answer it and break what the single one gives: a quota read against
everything on disk and nothing half written. So there is still **one download
at a time**, and what changes is who is next.

- **Two lines, one turn.** A waiting download stands in the managers' line or
  in the listeners', by its `requested_as`. When a download ends, the next is
  the oldest of the managers' line, or the oldest of the listeners' when no
  manager waits.
- **Listeners are not left waiting for ever.** After two downloads of
  managers in a row while a listener waited, the next turn is the
  listeners'. A manager queueing a whole show slows listeners to one turn in
  three and never stops them.
- **A download already running is never interrupted.** A manager waits for
  the one that runs, and for one of a listener's as well when the turn after
  it is the listeners'.
- The lines are in memory, as the single permit is today; at boot every
  `downloading` episode goes back to `new` (decision 2) and the lines start
  empty.
- An attempt given back while it waits keeps its place and spends nothing
  when its turn comes: it finds its `download_id` gone and makes no request
  (decision 2).

## What the tests hold

Beside one test for each refusal and each row of the table of decision 5:

- **two attempts on one episode**: asked, given back, asked by another
  account, and the first download ending last — nothing of the first is
  recorded, the second's file is intact and counted against the second
  account;
- **an attempt given back while it waits makes no request**;
- **two requests at once** do not both pass the count of waiting episodes;
- **a change of role**: an administrator demoted cannot remove what it asked
  for as a manager, and what it asked for as a listener before a promotion
  still counts as a listener's;
- **a deleted account**: its episodes count against the listeners' share and
  no account's, and a manager removes them;
- **a pasted channel** refuses a listener, and stops refusing once the
  directory knows it;
- **Subsonic** refuses a listener both methods (decision 6);
- **the order of the turns**: a manager ahead of listeners, and a listener
  after two managers.

## Left out

- **A switch on each pasted channel**, by which a manager would open one to
  listeners. A pasted channel is the managers'.
- **Automatic downloads** of new episodes, for anybody (RFC-025 left it out
  too).
- **A role an administrator grants.** Every account or none, by the setting.
- **A share per account that an administrator sets account by account.** One
  figure for the instance.
- **The desktop app and the Android client**, which read this API on their own
  schedule.

## The order of the work

1. The server: the migration, the bounds, both routes, the field in
   `GET /podcasts`, the documentation. One pull request.
2. The web client. One pull request.

## What is still open

- **The figures** — 2 GiB, 10 GiB, ten an hour, two and ten waiting, and two
  managers' turns before a listener's — are chosen here, not measured.
- **A copy given back while somebody plays it.** Where an open file can lose
  its name, the bytes stay on disk until the last listener's stream closes,
  and they are in no share meanwhile. It is bounded by the streams open at
  that moment and ends with them; counting the handles the media service
  holds would close it, and is not done here. A manager's deletion has
  always had the same gap.
- **An hour kept in memory is forgotten by a restart**, as RFC-034's is. The
  shares in bytes are not: they are read from the database.
