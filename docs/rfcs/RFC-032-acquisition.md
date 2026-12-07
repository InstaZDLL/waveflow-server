# RFC-032 — Acquisition requests and the worker

- **Status**: Proposed
- **Implemented by**: the acquisition pull request that adds this document.
  The *Status* field above never flips in this project; this line is the one
  that says what is running.
- **Date**: 2026-12-07
- **Authors**: the WaveFlow project
- **Depends on**: [RFC-002](RFC-002-waveflow-server-v2.md) (the one binary,
  SQLite, the one set of domain services, identifiers and timestamps),
  [RFC-016](RFC-016-audio-quality-analysis.md) (the quality the catalogue
  measures), [RFC-027](RFC-027-transcoding-profiles.md) (the format and bit
  rate vocabulary the acquisition quality borrows)
- **Concerns**: the embedded web client, native clients, library owners and
  managers, and the operator who runs an acquisition worker.

## Problem

A library is what the server already holds. Finding the record it is missing
is a different job: search a catalogue, choose a release, download it, convert
it, file it into a library and let the scan see it. The server has no queue for
that, no client API for it, and no place to record who asked, who approved, or
what became of it. The desktop and web clients cannot share an implementation,
and a browser talking to a separate service would carry a user's bearer across
an origin the server does not control.

## Decision 1 — the server owns the queue and the client API

The request, its decisions, its status and its audit trail live in
`waveflow.db`. Every client uses `/api/v2/acquisition/*`; there is no
`/acquire` client path, and no client is given a worker's address or token.

The server is the source of truth. A request exists and is readable even when
no worker is running.

## Decision 2 — the worker is external, optional and token-authenticated

Searching indexers, torrents, Soulseek and a VPN kill switch are an operator's
deployment, not the server's. The server talks to an operator-provided worker
at `WAVEFLOW_ACQUISITION_WORKER_URL` with
`WAVEFLOW_ACQUISITION_WORKER_TOKEN` (or a token file). The worker is not
shipped in the AGPL binary and no indexer credential lives there.

The worker does the searching and downloading. The server normalizes what it
returns: release groups and tracklists, never torrent rows, magnets, sizes,
seeders or indexer names.

## Decision 3 — the queue is SQLite, not a procedural cache

`acquisition_request` carries a UUID, the target library, the requester, the
decision, the MusicBrainz release group, the requested and approved quality,
the status, the worker lease and the progress. `acquisition_event` records
the readable timeline and the administrator's audit. A partial unique index
keeps one active request per library and release group; two clicks return the
same row.

The statuses are `pending`, `approved`, `acquiring`, `importing`, `completed`,
`not_found`, `failed`, `refused` and `cancelled`. Public ids are UUIDs and
timestamps are epoch milliseconds.

## Decision 4 — a member asks, a manager approves

Any member of the target library may request a release. A library's owner or
manager, or an instance administrator, may read that library's queue, approve
it, refuse it, or choose its quality. The caller's own requests are always
readable to the caller. A foreign library and a missing one answer `404`
alike; the actor comes from the bearer, never from a body or query parameter.

## Decision 5 — the worker pulls, leases and reports

The worker claims one approved request at a time with
`POST /api/v2/acquisition/worker/claim`; the response carries the library root
and metadata. While it works it heartbeats, carrying the bytes moved and the
total when its downloader knows them; if the lease expires, the request returns
to the queue. It reports `acquiring`, `importing`, `completed`, `not_found` or
`failed` to the status route, with the relative paths it filed. Only the worker
token opens these routes. A status that only repeats the current state with new
bytes is not written to the event trail; the queue row is the live view, and
the events are transitions.

A completed request queues a scan of its library. The worker does not need an
administrator's API token to make the library see the files.

## Decision 6 — quality is a server enum, chosen at approval

`source`, `flac`, `mp3-320` and `opus-160` are the vocabulary, validated by the
server. `WAVEFLOW_ACQUISITION_QUALITY` is the default; an approver may choose
another unless `WAVEFLOW_ACQUISITION_QUALITY_LOCKED` forbids it. The worker
executes the approved value.

## Decision 7 — off by default, bounded and private

`WAVEFLOW_ACQUISITION_ENABLED` is off; `GET /api/v2/capabilities` says whether
the routes are offered. Search and release are limited per account; a cover
answer carries a signed path valid for fifteen minutes, because an `<img>`
cannot send a bearer, and the worker limits covers per address behind the
server's own token. The server sends the
worker the search text, the release id, the quality and the library root; it
does not send a user's bearer or a library listing. The worker's own outbound
traffic is the operator's responsibility and is listed in
[the privacy guide](../guides/privacy.md).

## Consequences

- One API serves the web client, the desktop and any native client.
- The queue survives a worker outage, a server restart and a browser closing.
- The server gains no torrent, indexer or Soulseek dependency.
- An operator who wants acquisition must run and secure a worker; the server
  offers no built-in source.

## Alternatives considered

- **Let clients call the worker.** Rejected: the user's bearer would cross an
  origin the server does not control, and every client would need the worker's
  address and rules.
- **Put rqbit, Soulseek and the indexers in the server.** Rejected: one binary
  with SQLite is the accepted design; provider credentials and a torrent
  runtime do not belong in an AGPL server.
- **Keep the queue in a JSON file beside the worker.** Rejected: no tenancy,
  no audit, no migrations, and a restart or a second writer loses decisions.
- **Expose torrent rows to the client and request a magnet.** Rejected: the
  client is choosing a record; how it is fetched is the worker's business, and
  the search surface stays a catalogue rather than an indexer.

## Open questions

- A worker serving several libraries needs an explicit mapping from the
  server's library roots to its own filesystem; this RFC gives it one root per
  job, and the reference worker serves the one library it is configured with.
- Covers could become short-lived signed URLs instead of a public,
  rate-limited image route.
- A server-sent event stream could replace request polling once the queue is
  large enough to make polling wasteful.
