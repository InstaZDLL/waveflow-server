# Documentation

Everything about WaveFlow Server v2 that is not code, filed by what each
document is. Start with the guide for the surface you are working against; the
RFCs say why it is that way.

## Guides

What a client author or an operator reads first.

| Document | For |
|---|---|
| [Native API v2 guide](guides/api-v2-guide.md) | Clients of `/api/v2`: authentication, sessions, the resources and their errors. The full route list is the server's own `/reference` page. |
| [Subsonic and OpenSubsonic guide](guides/subsonic-api-guide.md) | Clients of the `/rest` façade: authentication, the methods served, the extensions, and where WaveFlow differs from the reference server. |
| [Running a WaveFlow Server](guides/operations.md) | Operators: the first account, backups and the instance key, reverse proxies, the optional features, scanning, older Subsonic clients and the probes. |
| [Nix](guides/nix.md) | Operators on Nix or NixOS: the flake, the service module, and the hashes a dependency change asks for. |
| [What leaves the server](guides/privacy.md) | Operators: every outbound request the server can make, and what it sends. |
| [Releasing, the R2 mirror and the GitLab standby](guides/releasing.md) | The maintainer: where a release goes, the second copy on GitLab and R2, and the day GitHub stops answering. |

## Compatibility

| Document | What it records |
|---|---|
| [Subsonic compatibility matrix](compatibility/subsonic-compatibility.md) | The real clients run against the façade, each run read back from the server, and every deviation and correction those runs led to. |
| [M3 — Symfonium validation](compatibility/M3-symfonium-validation.md) | The milestone record of the first Symfonium validation and its replayable procedure. Dated, and in French on purpose. |

## RFCs

The design decisions, one per document. A `Status` line never changes; the
`Implemented by` line names the pull requests that did the work.

| RFC | Subject |
|---|---|
| [RFC-002](rfcs/RFC-002-waveflow-server-v2.md) | WaveFlow Server v2: the architecture, and the frozen Subsonic contract |
| [RFC-003](rfcs/RFC-003-waveflow-sync-v2.md) | The desktop's user-data sync |
| [RFC-004](rfcs/RFC-004-local-server-reconciliation.md) | Reconciling a local library with a server |
| [RFC-007](rfcs/RFC-007-library-event-stream.md) | The library event stream |
| [RFC-008](rfcs/RFC-008-receiving-a-file.md) | Receiving a file |
| [RFC-009](rfcs/RFC-009-track-canvas.md) | A track's canvas |
| [RFC-010](rfcs/RFC-010-external-scrobbling.md) | External scrobbling |
| [RFC-011](rfcs/RFC-011-metadata-enrichment.md) | Server-side metadata enrichment |
| [RFC-012](rfcs/RFC-012-library-browser.md) | The library browser: folders as a view, filing as metadata |
| [RFC-013](rfcs/RFC-013-chosen-artist-imagery.md) | Chosen artist imagery |
| [RFC-014](rfcs/RFC-014-automatic-artist-banner.md) | An automatic artist banner |
| [RFC-015](rfcs/RFC-015-artist-credit-splitting.md) | Splitting a joined artist credit |
| [RFC-016](rfcs/RFC-016-audio-quality-analysis.md) | The real quality of a file, measured from its audio |
| [RFC-017](rfcs/RFC-017-sign-in-hardening.md) | Hardening sign-in |
| [RFC-018](rfcs/RFC-018-incremental-scan.md) | An incremental scan |
| [RFC-019](rfcs/RFC-019-exposure-hardening.md) | Exposure hardening: first-run setup, browser headers, upgrade copies |
| [RFC-020](rfcs/RFC-020-playlists-and-shares.md) | Playlists and shares |
| [RFC-021](rfcs/RFC-021-library-lifecycle-and-scan.md) | Libraries and scanning: exclusions, links, missing tracks, watching |
| [RFC-022](rfcs/RFC-022-playback-and-web-client.md) | Playback and the web client: loudness, install, AAC |
| [RFC-023](rfcs/RFC-023-hardening.md) | Bounded reads, FFmpeg's protocols, the API reference, disabled accounts |
| [RFC-024](rfcs/RFC-024-lyrics-stats-and-mixes.md) | LRCLIB lyrics, listening statistics, mixes and local similar songs |
| [RFC-025](rfcs/RFC-025-smart-playlists-and-podcasts.md) | Smart playlists and podcasts |
| [RFC-026](rfcs/RFC-026-no-jukebox.md) | No jukebox mode: why the server does not play on its own output |
| [RFC-027](rfcs/RFC-027-transcoding-profiles.md) | Transcoding profiles: per account and Subsonic client name |
| [RFC-028](rfcs/RFC-028-update-check.md) | Telling an administrator a new version is out: a manifest on R2, asked only once an administrator agrees |
| [RFC-029](rfcs/RFC-029-track-music-video.md) | A track's music video: found beside it by the desktop's rule, recorded by the scan, served by ticket |
| [RFC-030](rfcs/RFC-030-home-assistant-ingress.md) | The web client inside Home Assistant: a listener of its own for ingress, the prefix carried to the client, WaveFlow's own sign-in |
| [RFC-031](rfcs/RFC-031-oidc-sign-in.md) | Signing in through an OpenID Connect provider: Authorization Code + PKCE, accounts linked by issuer and subject, groups, a provider-only mode |
| [RFC-032](rfcs/RFC-032-musicbrainz-library-enrichment.md) | Completing the library from MusicBrainz: the desktop's engine on the server, filling gaps only, applied on its own only when sure, surviving the scan |
| [RFC-033](rfcs/RFC-033-external-workers.md) | External workers: one contract for the work the server does not do itself — registered workers that only call the server, grants by the people concerned, one typed job queue, files through RFC-008 |
| [RFC-034](rfcs/RFC-034-podcast-directory.md) | A podcast directory: finding a show without its feed, asked by the server under one budget, the server's country, open to every account while podcasts are on |
| [RFC-035](rfcs/RFC-035-podcast-downloads-for-every-account.md) | Podcast episodes downloaded for an account that is not a manager: every account may ask, under a share in bytes and counts of its own, a full quota refuses, the asker gives the copy back, Subsonic unchanged |
| [RFC-036](rfcs/RFC-036-received-files-filing-and-duplicates.md) | Received files, filing and duplicates: a library proves it can be written before it takes files, unfiled tracks follow their disk folders after a scan and received ones their tags, a track held in several versions is one row for every client, and an upload whose track is already there is refused with the track to link to |

## Plans and analyses

Thematic documents, kept current: each opens with the date and the `main`
revision of its survey, and a status line saying what has happened since.

| Document | Subject |
|---|---|
| [Metadata enrichment plan](plans/metadata-enrichment-plan.md) | The order in which RFC-011 was built, step by step |
| [Interface and missing features plan](plans/ui-and-missing-features-plan.md) | The interface requests and the features still missing, as issues |
| [Web client redesign plan](plans/web-client-redesign-plan.md) | Redrawing the client after a design study: the decisions to take, the constraints, the steps and what the whole is held to |
| [Standalone download plan](plans/standalone-download-plan.md) | The server as a double-clickable archive with FFmpeg beside it: licences, laptop mode, signing, release jobs |
| [OpenSubsonic gap analysis](analyses/opensubsonic-gap-analysis.md) | The façade against the OpenSubsonic specification |
| [Web client gap analysis](analyses/web-client-gap-analysis.md) | The embedded web client against Navidrome's |
| [Web client inventory](analyses/web-client-inventory.md) | Every screen of the client, who sees it and what it asks, taken before the redesign |
| [Desktop integration gap](analyses/desktop-v2-integration-gap.md) | The desktop app against server v2; closed, kept as a record |
| [Leaving chrono for jiff](analyses/chrono-to-jiff.md) | What the move of the server's dates measured, and what still carries `chrono` |

## Releases

The notes published with each stable release, one per tag, in
[`releases/`](releases/): [2.0.0](releases/v2.0.0.md),
[2.0.1](releases/v2.0.1.md), [2.1.0](releases/v2.1.0.md),
[2.1.1](releases/v2.1.1.md), [2.1.2](releases/v2.1.2.md),
[2.2.0](releases/v2.2.0.md), [2.2.1](releases/v2.2.1.md),
[2.2.2](releases/v2.2.2.md), [2.3.0](releases/v2.3.0.md),
[2.4.0](releases/v2.4.0.md), [2.5.0](releases/v2.5.0.md),
[2.5.1](releases/v2.5.1.md) and [2.6.0](releases/v2.6.0.md). The release
workflow refuses a stable tag that
has none. Every change, release by release,
is in the
[CHANGELOG](../CHANGELOG.md).
The screenshots the README shows are in [`screenshots/`](screenshots/).

## History

| Document | What it records |
|---|---|
| [M4 handoff](history/M4-handoff.md) | How milestones M0 to M6 closed. Dated, and in French on purpose. |

The session handoffs written between 2026-08-23 and 2026-09-15 were removed
once their content had moved into the guides, the plans and the issues; they
remain in the repository's history.
