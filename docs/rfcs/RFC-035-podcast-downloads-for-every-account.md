# RFC-035 — Podcast episodes downloaded for an account that is not a manager

- **Status**: Proposed
- **Implemented by**: nothing yet. The *Status* field above never flips in this
  project; this line is the one that says what is running.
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

Four things the issue left to decide were decided on 2026-12-24, and this RFC
is written around them:

- **every enabled account may ask** for an episode to be downloaded, not a
  role an administrator grants;
- **a full quota refuses**: nothing is ever deleted to make room;
- **an episode an account asked for is removed by that account or by a
  manager**;
- **Subsonic is unchanged.**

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
- With podcasts off the route answers what it answers today.

## Decision 2 — an episode remembers who asked, and as what

Two new nullable columns on `podcast_episode`, written when a download is
queued and cleared when the episode goes back to `new`:

- `requested_by`, the account, `ON DELETE SET NULL`;
- `requested_as`, `manager` or `listener`: what the account was **when it
  asked**, written once and never worked out again from its role. This is the
  rule RFC-034 gave a channel's origin, for the same reason: `requested_by`
  goes to `NULL` with its account, and a promotion or a demotion must move no
  episode from one count to the other.

Every episode stored today was asked for by a manager, and the migration says
so. A manager who asks again for an episode in `error` takes it over: the
episode is then a manager's.

An episode's item gains one field for the caller, `requested_by_me`, and
never the asker's identity: which account asked for what is not shown to
another account.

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
- **`WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES=0` closes this RFC.** The route then
  answers a listener `404` as it does today, and the web client shows no
  button. It is the operator's switch; there is no other.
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
- **The order of the refusals** is the order above: stored or running (`202`),
  deleted (`404`), the shares (`409`), the counts (`429`), the hour (`429`).
  An hour is spent only by a request that queued.

**What these bounds do not do.** One download runs at a time and may take
`WAVEFLOW_PODCAST_DOWNLOAD_TIMEOUT_SECS`, thirty minutes by default. Ten
episodes of listeners can therefore stand ahead of a manager's for hours. A
manager is not given a lane of its own here; it is in *What is still open*.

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

- The file is removed and the episode goes back to `new`, its `requested_by`
  and `requested_as` cleared. It stays in the list, and anybody may ask for it
  again under their own bounds.
- **It is allowed to the listener who asked, for an episode it asked for as a
  listener, and to every manager for any episode.** Any other account is
  answered `404`, as for an episode that does not exist.
- An episode being downloaded can be given back: the write that would have
  marked it `completed` finds it is no longer `downloading` and removes the
  file, which is what RFC-025 already does for an episode deleted meanwhile.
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
against it read `podcastRole` to decide what to show. The façade checks the
role itself before it calls the service the native route calls, so the two
surfaces still share one download.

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

The OpenAPI document and the native guide carry both routes, the new field,
the new refusals and `share_exceeded`.

## Decision 9 — the web client

- An episode in `new` or `error` shows **Download** to a listener when
  `downloads.allowed` is true, as it does to a manager.
- An episode the caller asked for (`requested_by_me`) shows **Remove the
  download** to a listener. A manager keeps **Delete**, and gains the same
  **Remove the download** for any stored episode.
- A listener sees its share where the episodes are listed: how much is used
  of how much.
- Each refusal of decision 3 has a sentence of its own, and `share_exceeded`
  one beside the other error codes of an episode.
- The sentence RFC-034 put in the Discover view, that a show cannot be
  listened to until a manager downloads its episodes, is said only when
  `downloads.allowed` is false.
- Nine locales, as everywhere.

## Left out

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

- **A manager behind listeners' downloads.** With one download at a time, an
  administrator's episode can wait behind ten of listeners'. A second permit
  kept for managers would answer it and would break the property the single
  permit gives, a quota read against nothing half written; it would need the
  quota reserved before a download starts. Not decided.
- **The figures of decision 3** — 2 GiB, 10 GiB, ten an hour, two and ten
  waiting — are chosen here, not measured.
- **An hour kept in memory is forgotten by a restart**, as RFC-034's is. The
  shares in bytes are not: they are read from the database.
