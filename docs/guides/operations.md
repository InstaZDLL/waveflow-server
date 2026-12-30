# Running a WaveFlow Server

What an operator has to know once the server is up: how to create the first
account, how to back it up, what to do when the instance key is gone, and the
one path whose query string must not reach a reverse proxy's access log. What
the server sends to other hosts, and how to stop it, is in
[privacy](privacy.md).

This guide covers the settings an operator usually changes, not all of them.
The core ones — bind address, data directory, database pool, token lifetimes,
scanning, transcoding and scrobbling — are listed with their defaults in
[`.env.example`](../../.env.example) at the root of the repository; every
setting is documented on its field of `Config`, in `src/config/`.

## The first account needs the setup token

Until an account exists, whoever creates the first one becomes the
administrator. So the setup screen, and `POST /api/v2/setup`, also ask for a
one-time **setup token** ([RFC-019](../rfcs/RFC-019-exposure-hardening.md)):

- by default the server draws one at boot and writes it to `setup-token` in
  the data directory. On Unix the file is readable by its owner only; on other
  platforms it takes the data directory's permissions, so protect that
  directory yourself. The log says where, and never prints the token:

  ```
  WARN no account exists yet: the first administrator is created with the setup token stored in this file path=/data/setup-token
  ```

  With the compose file: `docker compose exec waveflow cat /data/setup-token`;

- or choose it yourself with `WAVEFLOW_SETUP_TOKEN` (16 characters at least),
  and no file is written.

The setup screen gives that command too, under the token's field.

The token stops working, and the file is deleted, as soon as the first account
exists. Creating it from the command line instead
(`waveflow-server account create-admin`) needs no token: that already requires
a shell on the host. A server that finds an account at boot asks for nothing.

### The first library

`WAVEFLOW_MUSIC_DIR` names the folder the first library is made of. When the
setup screen creates the first administrator and no library exists yet, the
server registers that folder as the administrator's library, named `Music`,
private, and starts its first scan: the web player opens on the music rather
than on empty pages. The Docker image sets it to `/music`, where the compose
file mounts your music, so there is nothing to type. An empty folder is
registered all the same. Releases up to 2.3.0 do not do this: with one of
them, add the library by hand as below.

The read-only mount the compose file uses is enough to register and scan the
library. Uploads are another matter: a library takes none until an
administrator opens it from Administration (see
[Receiving files](#receiving-files)), and the files
it receives are written under `.waveflow-managed` at its root, which a
read-only mount refuses. Keep `:ro` unless you open the library to uploads,
and mount the folder writable only then.

Unset, setup creates no library, and one is added under **Settings →
Administration**, or with `waveflow-server library add`. A path that is not a
directory is passed over with a warning in the log, and setup succeeds anyway.
The setting is read only at setup: it never adds a second library, nor moves
the first. Creating the first account from the command line does not read it.

## Signing in through an identity provider (OIDC)

A server can let people sign in through the OpenID Connect provider the rest
of a homelab already uses — Authentik, Keycloak, Authelia, Pocket ID — beside
their WaveFlow password ([RFC-031](../rfcs/RFC-031-oidc-sign-in.md)). The
sign-in page then shows *Sign in with …* above the password form. The desktop
app needs nothing: it signs in through the server's own pages, so it gets the
button too.

| Setting | Default | What it does |
|---|---|---|
| `WAVEFLOW_OIDC_ISSUER` | unset | The issuer, exactly as the provider's discovery document names it, trailing slash included. Unset, none of this happens. |
| `WAVEFLOW_OIDC_CLIENT_ID`, `WAVEFLOW_OIDC_CLIENT_SECRET` | — | The client registered at the provider. Required with the issuer. |
| `WAVEFLOW_OIDC_SCOPES` | `openid profile` | Add `groups` for a provider that sends groups only when asked (Authelia, Pocket ID). |
| `WAVEFLOW_OIDC_NAME` | `single sign-on` | The provider's name on the button. |
| `WAVEFLOW_OIDC_TOKEN_AUTH_METHOD` | `client_secret_basic` | `client_secret_post` if the provider's client is registered that way. The server does not guess it from what the provider lists. |
| `WAVEFLOW_OIDC_USERNAME_CLAIM` | `preferred_username` | The claim a new account takes its username from. |
| `WAVEFLOW_OIDC_GROUPS_CLAIM` | `groups` | The claim that lists a person's groups. |
| `WAVEFLOW_OIDC_ALLOWED_GROUPS` | empty | Comma-separated. When set, someone in none of these groups is refused, at every sign-in. |
| `WAVEFLOW_OIDC_ADMIN_GROUP` | empty | When set, an account's role follows this group at each sign-in through the provider. |
| `WAVEFLOW_OIDC_AUTO_CREATE` | `true` | `false` to sign in only people whose account is already linked. |
| `WAVEFLOW_OIDC_ONLY` | `false` | `true` turns passwords off: the provider is the only way in. Read [Signing in through the provider alone](#signing-in-through-the-provider-alone) before setting it. |
| `WAVEFLOW_OIDC_AUTOSTART` | `false` | With `WAVEFLOW_OIDC_ONLY=true`, send the browser to the provider at once instead of showing its button. A sign-out or a refusal returns to the page and stays there. |
| `WAVEFLOW_OIDC_END_SESSION` | `false` | `true` makes *Sign out*, in a web session the provider opened, sign out of the provider too. Read [Signing out of the provider too](#signing-out-of-the-provider-too) before setting it. |

**What to register at the provider.** One redirect address,
`<WAVEFLOW_PUBLIC_URL>/login/oidc`, and a confidential client (one with a
secret). So OIDC needs `WAVEFLOW_PUBLIC_URL`, and the server refuses to start
when it, or the issuer, is not `https` — except on a loopback host, for a
trial on one machine. Signing in through the provider is done from that public
address: a page opened at another one says so.

**The ID token must be signed, and not encrypted.** Give the client an
asymmetric signing key (RS256, ES256 or similar): a token signed with the
client secret (HS256) is refused. Leave any encryption of the ID token off —
in Authentik, the provider's *Encryption Key* stays empty — since this server
reads signed tokens only; with one set, every sign-in fails and the log says
`the ID token is encrypted`. In Authentik, also check that the provider's
scopes include `profile` (the username and the groups) and `email`.

<a id="signing-out-of-the-provider-too"></a>
**Signing out of the provider too.** Signing out of WaveFlow ends WaveFlow's
session, not the provider's. Whoever opens WaveFlow next in that browser and
chooses *Sign in with …* is then signed straight back into the previous
account, without typing anything; with `WAVEFLOW_OIDC_AUTOSTART`, without even
the click. On a machine people share, set `WAVEFLOW_OIDC_END_SESSION=true`
([RFC-031](../rfcs/RFC-031-oidc-sign-in.md), decision 13):

- *Sign out* in a web session the provider opened then sends the browser to
  the provider's `end_session_endpoint` (OpenID Connect RP-Initiated Logout),
  which ends the provider's own session and sends the browser back to
  `<WAVEFLOW_PUBLIC_URL>/login`. **Register that address at the provider** as
  a post-logout redirect address — Keycloak's *Valid post logout redirect
  URIs*, for one — or the provider stops on its own page instead.
- It signs the person out of **every application that shares the provider's
  session**, not WaveFlow alone. That is why it is off by default.
- To name the session to the provider, the server keeps each such session's
  ID token, **encrypted under the instance key** like the Subsonic password,
  and deletes it when the session is signed out of or revoked, and within
  the hour after it expires. Without it,
  Keycloak asks the person to confirm, and a stricter provider may refuse.
- A provider whose discovery document names no `end_session_endpoint` is left
  as it is: the sign-out here happens, and the log says why it went no
  further. So does a provider whose discovery document cannot be fetched
  while the server holds no copy under an hour old. The server keeps that document for up to an
  hour and never contacts the endpoint itself, so a provider down at that
  moment fails in the browser, after the sign-out here has happened.
- Only the web player does this. A session signed in with a password, the
  desktop and Android apps, and Home Assistant's panel sign out as before.

**Give WaveFlow a host name of its own** (`music.example.org`) when other
services on the same host are not trusted as much. A browser sends a site's
cookies to every port of that host, and the session's cookies are no
exception.

**The first sign-in creates the account.** Its username is the username claim;
its role is `user`, or `admin` when the admin group lists it; it belongs to no
library until an administrator adds it to one; it has no password anyone
knows. The account is linked to the provider's subject (`sub`) and issuer,
never to a name or an email address, so renaming the person at the provider
renames nothing here. Nothing is created while the server has no account at
all: the first one is made by setup, with its token. An identity whose
username claim names an account that already exists is refused — that account
is never taken over — with the same message as every other refusal that would
name an account. The log, at `warn`, says which case it was, without the name.

**Setting up through the provider.** On a server with no account yet, the
setup page offers *Set up with …* beside the token: given the setup token, the
first person to come back from the provider becomes the administrator, linked
to that identity, and the first library is made from `WAVEFLOW_MUSIC_DIR` as
the password setup makes it. Two setups at once, through the provider or one of
each, make one administrator: the other is told the server was set up meanwhile
(`oidc_setup_closed`) and created nothing.

**Groups act on sign-in only.** Removing someone from an allowed group refuses
their next sign-in through the provider and revokes nothing: their open
sessions, API tokens and Subsonic password go on until they expire or an
administrator disables the account here. With `WAVEFLOW_OIDC_ADMIN_GROUP` set,
the role of a linked account is the provider's, and changing it by hand is
refused (`409 role_managed_by_provider`). The last enabled administrator is
never demoted by the group: the sign-in goes through and a `warn` line says
so.

**Linking an account that already exists.** Nothing links an account by its
name, so an account made before OIDC, or with a password, is linked one of
three ways:

- **By its owner**, signed in: *Settings › Account › Link to …* goes to the
  provider and back. The link is made only if the session that asked is still
  live when the provider answers, and only from a session a person opened, with
  a password or through the provider — an API token, or a session one
  authorized, is refused with `403 interactive_session_required`.
- **By an invitation**: *Administration*, on the account, *Invitation to link*,
  or `waveflow-server account oidc-invite --actor <admin> --username <name>`.
  It gives an address valid 24 hours, shown once, whose secret is in the
  fragment so no log or `Referer` carries it. Whoever opens it signs in at the
  provider, and that identity is linked to the account and signed in to it. A
  new invitation replaces the previous one. It is spent once the provider has
  answered for an identity, whatever the link then does; a sign-in declined or
  a provider unreachable leaves it usable, so the person tries the same address
  again. This is the way that needs no identifier from the provider, and the
  one for carrying accounts to a new issuer.
- **By the `sub`**: on the account, the *Subject (sub)* field, or
  `waveflow-server account link-oidc --actor <admin> --username <name>
  --subject <sub>`. It must be the `sub` this client receives, which is not
  always the identifier a provider's pages show: see each provider below.
  When unsure, send an invitation.

An identity already linked to another account, or an account already linked,
is refused (`oidc_link_conflict`). **Changing `WAVEFLOW_OIDC_ISSUER` matches no
existing link**, even for the same provider at a new address: send each account
an invitation after the change.

**Unlinking.** An owner unlinks in *Settings*, typing their password — the one
gesture that could leave them with no way in. So an account the provider created,
whose password nobody knows, cannot be unlinked by its owner until an
administrator gives it a password. An administrator unlinks on the account's
panel, or with `waveflow-server account unlink-oidc --actor <admin>
--username <name>`, with no password asked: for an account the provider created,
the panel says that it may be left with no way in, and to send an invitation or
set a password. Every link, unlink and invitation is in `audit_event`
(`oidc.linked`, `oidc.unlinked`, `oidc.invitation_issued`).

**What still uses a password.** The Subsonic apps sign in with their own
Subsonic password, which OIDC cannot replace. The Android app signs in with a
username and password, so it cannot sign in an account the provider created
until it learns the browser sign-in the desktop uses.

### Signing in through the provider alone

**If the provider is gone, this is how you get back in.** Set
`WAVEFLOW_OIDC_ONLY=false` and restart: passwords work again for every account
that has one. If none has a password anyone knows, create an administrator
with `waveflow-server account create-admin --username <name>`, its password
taken from `WAVEFLOW_ACCOUNT_PASSWORD`, sign in with it, and link the
accounts to the right identity again with `account oidc-invite` or
`account link-oidc`. The command line is never refused: whoever runs it already
holds the database and the instance key. Nothing else reopens a password.

`WAVEFLOW_OIDC_ONLY=true` makes the provider the only way in
([RFC-031](../rfcs/RFC-031-oidc-sign-in.md), decision 7). The server refuses to
start with it and no `WAVEFLOW_OIDC_ISSUER`. Then:

- **No password signs anyone in.** Both sign-in routes answer
  `403 password_sign_in_disabled`, before the limiter counts anything,
  administrators included. The sign-in page shows the provider's button alone.
- **No web password is set.** The administration page creates an account
  without one, linked at once to the `sub` given, or later by an invitation;
  the API refuses `web_password`. The password setup is closed, even with the
  right token: the first administrator is made through the provider.
- **What opens a new way in needs a session the provider opened**: pairing a
  device (the native consent), issuing an API token to oneself or to someone
  else, setting a Subsonic password or key, creating an account, issuing a link
  invitation and typing a `sub`. A password session, a delegated one or an API
  token is refused with `403 provider_sign_in_required`, whatever its scopes.
  Subsonic's `createUser`, `updateUser` with a `password` and `changePassword`
  answer error 50.
- **What is not a new way in stays as it was.** Revoking anything, and
  administering accounts that exist — their role, libraries, disabling,
  deleting — are governed by the caller's role and scopes, from any credential.
- **Each boot ends what the provider did not open**, before the listener opens:
  every session not born of the provider is revoked — web and native, delegated
  ones and those made before origins were recorded included — and every
  unredeemed consent code likewise. One `oidc.only_enforced` audit event counts
  them. Turning the mode off later restores none of them.
- **API tokens and Subsonic passwords survive**, with their scopes and
  expiry: a script keeps the rights it was given. It cannot use them to open a
  new way in, by the list above.
- **Inside Home Assistant's panel nobody can sign in**, since the provider's
  redirect cannot come back there: open the server's own address.

**Going to the provider without a click.** In this mode the sign-in page shows
the provider's button alone. `WAVEFLOW_OIDC_AUTOSTART=true` sends the browser
there at once instead. The page stays where it is after a sign-out, so a
provider that still holds a session does not sign the person straight back in,
and after a refusal, so the same refusal does not come back in a loop: the
button starts the sign-in again. A new visit, a reload included, goes straight
to the provider. The setting does nothing while passwords are on, nor inside
Home Assistant's panel.

**Moving an instance into the mode.** Alongside first: everyone links their
account from *Settings*, and the administration page lists the accounts not
linked yet — the ones the switch would lock out. Review the API tokens on the
same page: they survive the switch, an administrator's included. Then set the
variable and restart.

### Per provider

**Keycloak** — tried against Keycloak 26. Create a client with *Client
authentication* on and the *Standard flow*, and add
`<WAVEFLOW_PUBLIC_URL>/login/oidc` to its *Valid redirect URIs*. The issuer is
`https://<keycloak>/realms/<realm>`. Groups need a mapper on the client's
dedicated scope: *Group Membership*, token claim name `groups`, *Full group
path* off, added to the ID token and to userinfo. The `sub` is the user's *ID*
in the admin console.

**Authentik** — tried against Authentik 2025.8. Create an application with an
*OAuth2/OpenID Provider*: client type *Confidential*, redirect URI
`<WAVEFLOW_PUBLIC_URL>/login/oidc` in *Strict* mode, and a **signing key
selected**. Without one, Authentik signs ID tokens with the client secret
(HS256), which WaveFlow refuses. Keep the `openid`, `profile` and `email`
scope mappings; `profile` carries the groups. The issuer is
`https://<authentik>/application/o/<slug>/`, trailing slash included. With the
default subject mode, *Based on the User's hashed ID*, the `sub` is the user's
`uid`.

**Authelia** — not tried against a live instance; from Authelia's
documentation. Declare a client under `identity_providers.oidc.clients` with
`public: false`, its secret, `redirect_uris` set to the address above,
`scopes: [openid, profile, groups]` and `token_endpoint_auth_method` matching
`WAVEFLOW_OIDC_TOKEN_AUTH_METHOD`. Recent versions put the username and the
groups in the userinfo answer rather than the ID token; WaveFlow reads both.
Set `WAVEFLOW_OIDC_SCOPES=openid profile groups`. Authelia shows no `sub`
anywhere: link existing accounts by invitation.

**Pocket ID** — not tried against a live instance; from Pocket ID's
documentation. Create an OIDC client with the callback URL above, not public.
Groups come with the `groups` scope: set
`WAVEFLOW_OIDC_SCOPES=openid profile groups`. Where its pages show the `sub`
has not been checked: link existing accounts by invitation.

**When it fails**, the sign-in page says which of a few things happened —
the provider could not be reached, the sign-in was declined there, it did not
go through, the person is in no allowed group, no account is linked and
none could be created, or — for a link — the identity or the account is
already linked. The server's log has a `warn` line with the reason,
and never a code, a token or a claim's value.

## Back up two files, together

```bash
waveflow-server database backup  --output /backups/waveflow-2026-09-16
waveflow-server database restore --input  /backups/waveflow-2026-09-16
```

`data/waveflow.db` and `data/instance.key` are **one unit**: the encrypted
Subsonic credentials cannot be recovered with one without the other. The database
stores a non-secret fingerprint of the key, so a mismatched pair is rejected at
startup rather than after it has replaced your data. Restore runs before SQLite
is opened, and moves the previous pair into a timestamped recovery directory.

**Stop the server before a restore.** If it was killed rather than stopped,
`waveflow.db-wal` is still beside the database with its last writes in it: the
restore moves that log into the recovery directory with the database, so the
restored one starts without it, and `database restore --input` on that
directory brings back the previous database with those writes. Run that
restore with the version that made the directory, or a later one: the
`database restore` of 2.5.1 and earlier accepts it and succeeds, but copies
the database file alone and leaves the log's writes behind.

The pair is the catalogue and every account's data, but not every byte the
server keeps. Beside it in the data directory, `artwork_dir` holds the artist
portraits and banners that were chosen or downloaded, the canvas store the
canvases sent to the server, and `podcasts/` the episodes an administrator
downloaded: none of them can be extracted again from your files. Back up the
whole data directory, with the pair taken by `database backup`, if you want
them back after a restore.

### A copy before every upgrade

When a new version has migrations to apply, the boot first copies the database
and its key into `pre-migration-<epoch ms>/` in the data directory, in the same
layout as `database backup` — so if the upgrade fails, the error names the copy
and the way back is:

```bash
waveflow-server database restore --input /data/pre-migration-1761350000000
# then start the previous release
```

The newest `WAVEFLOW_MIGRATION_BACKUPS` copies are kept (3 by default) and older
ones made this way are deleted; nothing else in the data directory is touched.
A fresh database, or one already up to date, is never copied. Each copy is the
size of the database: if that is a problem, set `WAVEFLOW_MIGRATION_BACKUPS=0`
and keep backups of your own. A copy that cannot be made — a full disk — stops
the boot before anything is applied. So does a missing or mismatched
`instance.key` beside a database that was bound to one: restore the pair, or
see the commands for a lost key below.

## When the key is gone, or has to change

A container moved without its volume, a key left out of a copy, a key that ended
up somewhere it should not have been. The server will not start:

```
instance.key does not match waveflow.db; restore the database and key from the same backup bundle
```

**Restore the bundle if you still have one** — that is what the message is for,
and it costs nothing. What follows is for when the key is genuinely
unrecoverable, or when it must be replaced because it leaked.

### What you lose, and what you keep

This is the **adoption** case below, where the key is genuinely gone. A
rotation, where you still hold it, loses nothing from the left-hand column.

Almost everything is unaffected either way, because almost nothing is
encrypted:

| Lost, and re-entered by hand | Survives untouched |
| --- | --- |
| The Subsonic credential of every account — the dedicated password **and** the `wfsk_` API key beside it | Every account, and its web password — Argon2id, never encrypted |
| Every external scrobbling link (Last.fm, ListenBrainz, Maloja), and the listens queued behind it | The whole catalogue: tracks, albums, artists, libraries and their members |
| | Favourites, ratings, playlists, play queues, listening history, bookmarks |

The API key is not encrypted — it is stored as a SHA-256 hash, which no key
change can touch — but it shares its row with the password that is, and the
columns are `NOT NULL`. So the row goes whole. `credential set` mints a new
password **and** a new API key, and both have to reach the client.

Shares are kept but **their public URLs change**: a share token is derived from
the instance key rather than stored, so every link handed out under the old key
stops resolving. The commands below recompute the stored hash under the new
key, which is what keeps the share reachable at its new address instead of
stranding it at an old one nobody can produce again.

Stream tickets are sealed under the key too. They last an hour and are minted on
demand, so nothing has to be done about them — but it is also why a leaked key
matters even when almost nothing is encrypted under it: whoever holds one can
mint a ticket for any track they can address.

### Two commands, because there are two situations

They are named apart rather than separated by a flag, because one preserves
exactly what the other destroys.

Both run with the server **stopped**: they take the database exclusively, and
refuse to run at all while another process is holding it. And both are a reading until you say
otherwise — without `--confirm` they count what the change costs, print it,
and change nothing at all. Not even a pending migration: if the binary carries
migrations this database has not run, the reading says so and stops, because
applying one is a change and this half makes none.

**The old key is in hand**, and you want a different one — it leaked, or it is
simply time:

```bash
waveflow-server key rotate             # what it would cost
waveflow-server key rotate --confirm
```

Every encrypted value is read with the old key and written back under the new
one. Nothing is lost at all; the share URLs change and that is the whole of it.

**The old key is gone**, and nothing can be carried over:

```bash
waveflow-server key adopt
waveflow-server key adopt --confirm
```

The Subsonic credentials and the scrobbling links go, the queued listens with
them, and a fresh key is bound to the catalogue you already had. `adopt`
refuses outright when the key beside the database still opens it: that is a
rotation, and a rotation costs nothing.

Both move the previous pair into a timestamped `data/pre-key-…` directory
before touching anything — before any pending migration as well as before the
key, so what is in there is the database as the command found it. The way
`database restore` does.

Afterwards, re-set the Subsonic credential of each account with
`credential set` and hand each client its new password and API key, re-link
any scrobbling destination, and **take a fresh backup**: the new key is exactly
as unrecoverable as the one you just replaced.

**Not by hand.** Deleting `subsonic_credential`, `scrobble_link` and
`instance_metadata` in SQL — which is what this page documented before the
commands existed, and what was verified end to end on a real instance of 164
tracks, 130 albums and 160 artists — does bring the catalogue back under a new
key. What it also does is strand every share: the stored token hash was
computed from the old key, no later key can produce it again, and the owner is
shown a URL that answers 404. That is the difference the commands carry.

## One path whose query string must not reach your proxy's log

If you link Last.fm **through a browser**, keep the query string out of the
access log on this path — and only its log, since the token in it is what the
route exists to receive:

```text
/api/v2/scrobble-links/lastfm/callback/
```

Last.fm returns the browser there with `?token=…` appended. That token is worth
an hour and worth a profile: whoever holds it can exchange it for a session key
and start receiving somebody else's listens.

This server keeps none of it — traces record the path only, that path is redacted
in them, the answer carries `no-store` and `no-referrer`, and it redirects at
once to an address with no token in it. **A reverse proxy logs the full request
line by default.** The component that keeps nothing sits behind the component
that keeps everything, and only its operator can close that.

On nginx, log that location with `$uri`, which is the path without the query,
rather than `$request`, which includes it:

```nginx
log_format waveflow_no_query '$remote_addr - $remote_user [$time_local] '
                             '"$request_method $uri $server_protocol" $status '
                             '$body_bytes_sent "$http_referer" "$http_user_agent"';

location /api/v2/scrobble-links/lastfm/callback/ {
    access_log /var/log/nginx/access.log waveflow_no_query;
    proxy_pass http://waveflow:4533;   # passes the URI on unchanged, query included
}
```

Caddy can drop the parameter itself rather than the whole query, through its
access log's `query` filter with a `delete token` action — see their log-filter
documentation for the syntax your version takes. For anything else, the question
to ask of its access-log format is whether the query string can be excluded;
dropping the whole path field is blunt but valid.

These are illustrations to adapt, not configuration this repository tests —
nothing here can reach your proxy. **The command-line journey avoids the whole
question**: no browser comes back, so no token ever travels in a URL. See the
[native API guide](api-v2-guide.md#external-scrobbling).

## Behind a reverse proxy, generally

The server speaks plain HTTP only. Anything reached from outside your own
network goes through a reverse proxy that terminates TLS: a Subsonic client
sends its credentials, or a token derived from them, with every request, and
over plain HTTP anyone on the path reads them.

How the container publishes its port follows from where that proxy runs. The
`-p 4533:4533` of the README, and the `ports` line of `docker-compose.yml`,
publish plain HTTP on every interface of the host:

- **No proxy, listening at home only**: keep it, on a network you trust, with
  the port closed to the internet at your router or firewall.
- **A proxy on the same host**: publish on the loopback only,
  `-p 127.0.0.1:4533:4533`, so that only the proxy reaches the server.
- **A proxy in a container**: publish nothing. Put both containers on one
  Docker network and point the proxy at `http://waveflow:4533`.

| Variable | Why |
| --- | --- |
| `WAVEFLOW_PUBLIC_URL=https://music.example.com` | So a created share returns an absolute, externally usable URL |
| `WAVEFLOW_ALLOWED_ORIGINS=…` | Browser-hosted clients such as Feishin. Listed explicitly — **wildcards are rejected**, so credential-bearing requests can never be opened to arbitrary sites |
| `WAVEFLOW_TRUSTED_PROXIES=10.0.0.2` | The proxy's own address, or a CIDR block such as `172.16.0.0/12` for a Docker network. Without it, every client reaches the server from the proxy's address, and they all share one sign-in budget per account |

### The recommended setup: Caddy in the same compose file

[`packaging/caddy/`](../../packaging/caddy/) holds a `docker-compose.yml` and a
`Caddyfile` that do all of the above. Copy both into one directory, write a
`.env` beside them, and start it:

```bash
cat > .env <<'END'
WAVEFLOW_DOMAIN=music.example.com
WAVEFLOW_MUSIC_PATH=/path/to/music
END
docker compose up -d
```

Compose reads that `.env` on every command run from the directory, so `docker
compose exec`, `logs` and `down` work too. They would refuse to start without
`WAVEFLOW_DOMAIN`.

- **The server publishes no port.** Only Caddy reaches it, over a network of
  their own, and Caddy answers on 80 and 443. Port 80 redirects to `https://`
  and is how Let's Encrypt checks a public name.
- **`WAVEFLOW_PUBLIC_URL` and `WAVEFLOW_TRUSTED_PROXIES` are already set.** The
  first follows from `WAVEFLOW_DOMAIN`. The second names Caddy's fixed address
  on that network, so each client keeps its own sign-in budget. Caddy replaces
  whatever `X-Forwarded-For` a client sends with the address it sees, so a
  client cannot claim another one.
- **The certificate follows from the name.** A public name gets one over ACME,
  renewed by Caddy: from Let's Encrypt, or from ZeroSSL, which Caddy falls back
  to when Let's Encrypt cannot issue. Its DNS must point at the host, and ports
  80 and 443 must reach it from the internet. To hold Caddy to one authority,
  name it in the `Caddyfile` with `tls { issuer acme { dir … } }`. A name ending in `.internal` or
  `.home.arpa`, `localhost` or an IP address gets one from Caddy's own local
  authority, and nothing is asked of the internet. Uncomment `tls internal` in
  the `Caddyfile` to use that authority for any other name.
- **Caddy follows its major version, `caddy:2`**, so it can take its security
  fixes without a WaveFlow release: `docker compose pull` then
  `docker compose up -d`. `up -d` alone keeps the image already pulled.
- **Keep the `caddy-data` volume.** It holds the certificates and the local
  authority. Losing it makes every device that trusted the old root distrust
  the new one.

The first account and the library are created as on the README, through the
`waveflow` service: `docker compose exec waveflow cat /data/setup-token`.

**Moving an existing server.** The Caddy file keeps its data in a volume of
its own, `waveflow-caddy-data`, so on its own it starts a new and empty server.
To carry an existing one over:

1. Stop the old server, keeping its volume. Two servers must never run on the
   same volume, and the old one would also keep publishing plain HTTP on 4533.
   - Started with the root `docker-compose.yml`: `docker compose down` in its
     directory, **without `-v`**, which would delete the volume.
   - Started with the README's `docker run`: `docker stop waveflow`, which
     lets the server finish what it is writing, then `docker rm waveflow`,
     which removes the container and leaves the volume.

   `docker ps --filter publish=4533` should then list no container.
2. Find the volume's name with `docker volume ls`: `waveflow-data` for the
   `docker run`, `<project>_waveflow-data` for the root compose file, where the
   project is that file's directory name.
3. Add `WAVEFLOW_DATA_VOLUME=<that name>` to the new `.env`, then
   `docker compose up -d`. The server starts on its accounts, libraries and
   instance key as they were. Compose warns that the volume was not created by
   this project, which is expected.

**A certificate your devices do not trust breaks more than a warning.** Chrome
and Edge refuse to register the web client's service worker on a page with a
certificate error, so offline listening is unavailable even after the warning is
accepted. Most Android apps, Subsonic clients included, ignore an authority the
user installs, since Android 7. So for the local authority, install its root on
each device that uses a browser:

```bash
docker compose cp caddy:/data/caddy/pki/authorities/local/root.crt waveflow-root.crt
```

For phones, a name that Let's Encrypt can certify is the reliable route even on
a network the internet cannot reach: a domain whose DNS provider Caddy can
answer the DNS challenge with (that takes a Caddy build with the provider's
module), or a `.ts.net` name that Tailscale certifies. Caddy fetches that
certificate from the local `tailscaled`, so HTTPS must be enabled for the tailnet
and the Caddy container needs the daemon's socket,
`/var/run/tailscale/tailscaled.sock`, mounted. That variant is not part of the
files here, and was not tried.

**Already running nginx?** The same as the `Caddyfile`, for a server whose
container is reachable as `waveflow`:

```nginx
# In the http block: /api/v2/sync/socket is a WebSocket.
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}

server {
    listen 443 ssl;
    server_name music.example.com;
    # ssl_certificate and ssl_certificate_key: yours, from certbot or elsewhere

    # Above the largest request the server takes by default: an artist
    # portrait of 10 MiB. nginx's own default, 1 MiB, refuses an upload chunk.
    client_max_body_size 16m;

    location / {
        proxy_pass http://waveflow:4533;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        # A scan's progress is a server-sent event stream, which buffering
        # would hold back until the scan ends.
        proxy_buffering off;
    }
}
```

nginx logs the full request line by default, so it also needs the
[callback rule](#one-path-whose-query-string-must-not-reach-your-proxys-log);
Caddy keeps no access log unless you add one.

The Caddy files were checked by hand on 2026-10-30 against Caddy 2.11, with a
`.home.arpa` name, an `.internal` name and an IP address, and the move above
from the root file with an account on it. The nginx block is an
illustration; nothing in CI runs either.

### Sign-in attempts are limited per client

Failed sign-ins are counted per client address and account: twenty in a sliding
minute, on the native API, the web client and the Subsonic façade alike. Past
that, the next attempt from that address is refused without being checked
(`429` with `Retry-After: 60`, or Subsonic's error 40) until the minute has aged
out. Another address keeps its own budget, so a stranger guessing at an account
never locks its owner out. API keys are not throttled: they are random 256-bit
secrets. [RFC-017](../rfcs/RFC-017-sign-in-hardening.md) carries the reasoning.

Behind a reverse proxy, name it in `WAVEFLOW_TRUSTED_PROXIES` so the server reads
the real client from `X-Forwarded-For`. **List only a proxy that appends the
address it received the connection from** to that header: nginx with
`proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`, Caddy and
Traefik by default. The header is read from the right, past the listed proxies,
so whatever a client writes there itself is never taken for its address. A proxy
that passes a client's header on unchanged would let each guess claim a fresh
address; leave such a proxy out of the list.

Refusals are summarised in the log once a minute at most, with the first
throttled attempt after a quiet minute logged at once. So is the first
`a stored password hash cannot be read` — an account whose stored hash is
damaged answers `503` to every sign-in, and its count in the summary is
`unreadable_hashes`. No line names the account, the address or the key.

### Security headers are set by the server

The web client is served with a Content-Security-Policy, `X-Frame-Options:
SAMEORIGIN`, `X-Content-Type-Options: nosniff` and `Referrer-Policy:
same-origin`; public shares under `/share/` with `Referrer-Policy: no-referrer`,
since their token is the path. If your proxy adds or rewrites these headers,
make sure it does not loosen them — above all, keep framing limited to the
server's own origin. The policy allows
media from any `http:` or `https:` host, because internet radio is played
straight from the station. `/rest` carries none of these headers.

Every tunable is a field on `Config` in
[`src/config/mod.rs`](../../src/config/mod.rs), with its environment variable documented on
it. That file is the authority; this page is not a copy of it.

## Switching metadata enrichment on

**Off by default, and an upgrade leaves it off.** A server that has not been
told otherwise makes no request to any metadata provider.
[RFC-011](../rfcs/RFC-011-metadata-enrichment.md) carries the reasoning.

```bash
WAVEFLOW_METADATA_PROVIDERS=lastfm
WAVEFLOW_METADATA_LASTFM_KEY=…   # your own Last.fm API application's key
```

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_METADATA_PROVIDERS` | empty | The switch: an ordered, comma-separated list. Empty is off. The providers are `lastfm` (biographies and similar artists), `deezer` (artist portraits, no key) and `theaudiodb` (artist banners only — not its biographies) |
| `WAVEFLOW_METADATA_LASTFM_KEY` | — | Required when `lastfm` is listed; the server refuses to start without it. No key ships in the binary |
| `WAVEFLOW_METADATA_THEAUDIODB_KEY` | — | Required when `theaudiodb` is listed; the server refuses to start without it. TheAudioDB's public test key is not used |
| `WAVEFLOW_METADATA_IMAGES` | on | `off` keeps the lookups and refuses artist image downloads; `deezer` and `theaudiodb` are then not asked at all, since images are all they are asked for |
| `WAVEFLOW_METADATA_TTL_DAYS` | 30 | How long an answer with content is kept before it is asked again |
| `WAVEFLOW_METADATA_MISS_TTL_DAYS` | 7 | How long "the provider knows nothing about this artist" is kept |
| `WAVEFLOW_METADATA_RATE_PER_SEC` | 4 | Requests per second, per provider. TheAudioDB is never asked faster than once every two seconds, its free tier's ceiling, whatever this says |
| `WAVEFLOW_METADATA_REQUEST_TIMEOUT_SECS` | 10 | How long one request may take before it counts as unanswered |

**Scrobbling's Last.fm key does not switch this on.** An application you
registered for submitting listens is a different consent from lookups about your
whole catalogue. You may place the same key in both variables; each one switches
on only its own feature.

**What the server starts contacting.** `ws.audioscrobbler.com`, over https, and
only when somebody opens an artist. Nothing is fetched at scan time. Each
request carries the artist's name and your key, and no redirect is followed.
Requests are spaced to the rate above, and simultaneous visits to one artist
share one request.

With `deezer` listed, also `api.deezer.com`, which needs no key, and then the
picture it names — but only from Deezer's image hosts
(`e-cdns-images.dzcdn.net`, `cdn-images.dzcdn.net`), only over https, only at
a public address (the address checked is the one connected to), only a JPEG,
PNG or WebP by its own bytes, and at most 10 MiB. A picture that fails any of
these is not fetched and the artist is remembered as having none until the
short TTL runs out.

With `theaudiodb` listed, also `www.theaudiodb.com`, with your key in the
request path, and then the artist's **fanart** — the wide photograph the
artist page draws behind its header when no banner was chosen by hand —
under the same rules, from TheAudioDB's image hosts (`r2.theaudiodb.com`,
`www.theaudiodb.com`). Its fanarts are tried in order and the first real one
is kept; the 1000×185 strips TheAudioDB calls banners are never asked for.
A banner chosen by hand always wins over it, and the page credits TheAudioDB
whenever its fanart is the one shown. If a later answer no longer offers the
fanart, the artist goes back to having no automatic banner; a request that
fails changes nothing.

**What it stores.** In `waveflow.db`, for each provider and each artist name
asked about: the biography, the ranked list of similar artists by name, the
portrait's and the banner's hashes, whether the provider knew the artist, and
when to ask again.
The portrait itself goes in the artwork store beside the covers, and every
artist with that name shows it through the `coverArt` it already carries —
**back it up with the rest of `artwork_dir`**: unlike a cover, it cannot be
extracted again from your files, only downloaded again once the cache entry
expires. Nothing in it belongs to an
account, and nothing records who asked. A failed request stores nothing, so the
next visit asks again.

**What it logs.** The provider and a verdict, such as `answered HTTP 503` —
never the request URL, which carries your key.

## Switching scrobbling on

Scrobbling takes two steps, by two people. The operator declares where listens
may go; then **each account links its own**, under **Settings → External
scrobbling**, with a credential that belongs to that account alone. Until an
account links a destination, nothing is queued for it and nothing leaves.
[RFC-010](../rfcs/RFC-010-external-scrobbling.md) carries the reasoning, and
[privacy](privacy.md#scrobbling-listenbrainz-maloja-lastfm) says exactly what
is sent.

| Destination | What the operator sets | What each account pastes or does |
| --- | --- | --- |
| ListenBrainz | Nothing: `https://api.listenbrainz.org` is declared by default | Its **user token**, from the settings of its account on listenbrainz.org |
| Maloja | `WAVEFLOW_SCROBBLE_MALOJA_URL`, the address of the instance | An **API key** created in that Maloja's admin panel |
| Last.fm | `WAVEFLOW_SCROBBLE_LASTFM_API_KEY` and `WAVEFLOW_SCROBBLE_LASTFM_SECRET`, from an [API application](https://www.last.fm/api/account/create) you register, and an `https` `WAVEFLOW_PUBLIC_URL` | **Connect to Last.fm**: Last.fm asks the person to approve, then sends them back |

```bash
WAVEFLOW_SCROBBLE_MALOJA_URL=https://maloja.example.com
WAVEFLOW_SCROBBLE_LASTFM_API_KEY=…
WAVEFLOW_SCROBBLE_LASTFM_SECRET=…
```

"Offered by this server. Your account is not linked to it yet." on the
Settings page therefore means the operator's part is done and the account's is
not. **The metadata key is not a scrobbling key**: `WAVEFLOW_METADATA_LASTFM_KEY`
switches on artist biographies, never scrobbling, and the Last.fm row says so
until its own two variables are set. You may register one Last.fm application
and place its key in both.

- **Last.fm without `https`.** The approval starts on last.fm and comes back to
  `WAVEFLOW_PUBLIC_URL`, so without an `https` one the row shows *Unavailable
  here*. Whoever has a shell on the host can still link an account from the
  command line (`waveflow-server scrobble authorize`, then `scrobble exchange`).
- **Several instances.** Each `…_URL` also takes a comma-separated list of
  `name=url` pairs, `alice=https://…,bob=https://…`, and each account picks one
  by name. Setting one to the empty string declares no instance: that is how
  ListenBrainz is switched off.
- **Plain `http`.** Refused, since the request carries a personal token, unless
  `WAVEFLOW_SCROBBLE_ALLOW_PLAINTEXT=true`, and even then only towards a
  private address or a local name (`.local`, `.internal`, `.home.arpa`).

With the compose files in this repository, write these lines in the `.env`
beside them; the compose file passes the Maloja and Last.fm ones on. The
others (the plaintext switch, several ListenBrainz instances) have to be added
under `environment` first.

## Switching lyrics from LRCLIB on

**Off by default, and an upgrade leaves it off.**
[LRCLIB](https://lrclib.net) is a free lyrics database that needs no key. With
it switched on, a track that has no lyrics of its own — no embedded lyrics, no
`.lrc` or `.txt` beside the file, no uploaded sheet — is looked up the first
time somebody asks for its lyrics. Lyrics from the files and uploads always win;
LRCLIB only fills an empty answer.
[RFC-024](../rfcs/RFC-024-lyrics-stats-and-mixes.md) carries the reasoning.

```bash
WAVEFLOW_LYRICS_PROVIDERS=lrclib
```

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_LYRICS_PROVIDERS` | empty | The switch. Empty is off; `lrclib` is the only provider. A name the server does not know refuses to start |
| `WAVEFLOW_LYRICS_TTL_DAYS` | 30 | How long lyrics found are kept before LRCLIB is asked again |
| `WAVEFLOW_LYRICS_MISS_TTL_DAYS` | 7 | How long "LRCLIB has nothing for this track" is kept |
| `WAVEFLOW_LYRICS_RATE_PER_SEC` | 2 | Requests per second |
| `WAVEFLOW_LYRICS_REQUEST_TIMEOUT_SECS` | 10 | How long one request may take before it counts as unanswered |

**It is not the metadata switch.** Naming `lastfm` or `deezer` in
`WAVEFLOW_METADATA_PROVIDERS` does not turn lyrics on, and the reverse: a lyrics
lookup sends a track's title, album and duration at the moment it is played,
which is a different thing to agree to than asking about an artist's name.

**What the server starts contacting.** `lrclib.net`, over https, and only when
somebody opens the lyrics of a track without any — the playing screen, a track's
properties, a Subsonic client calling `getLyricsBySongId` or `getLyrics`. Never
at scan time. Each request carries the artist, the title, the album and the
duration, and a User-Agent naming this project; no redirect is followed, and an
answer over 1 MiB is refused. Simultaneous asks for one track share one request.
The person asking waits at most four seconds; a slower answer is kept for the
next listen. [`privacy.md`](privacy.md) lists exactly what is sent.

**What clients see.** The native API and the web client credit the sheet to
LRCLIB (`source: "lrclib"`); Subsonic clients get the sheet, synced when LRCLIB
has timings, with no credit, because the frozen `structuredLyrics` element has
no field for one.

**What it stores.** In `waveflow.db`, keyed by a digest of what was sent: the
synced and plain lyrics, or that LRCLIB had none or called the track an
instrumental, and when to ask again. A failed request stores nothing, so the
next ask tries again.

**What it logs.** A verdict, such as `answered HTTP 503` — never the request
URL, which carries the title and the artist.

## Switching the radio directory on

**Off by default, and an upgrade leaves it off.**
[radio-browser.info](https://www.radio-browser.info) is a free directory of
internet radio stations that needs no key. With it switched on, the web
client's Radio page lists the most played and trending stations, by genre, by
country or by name, and a member plays one or adds it to their stations in one
click. Typing a station's address still works either way.

```bash
WAVEFLOW_RADIO_DIRECTORY=true
```

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_RADIO_DIRECTORY` | `false` | The switch |
| `WAVEFLOW_RADIO_DIRECTORY_CACHE_MINUTES` | 30 | How long an answer is kept before the directory is asked again |
| `WAVEFLOW_RADIO_DIRECTORY_REQUEST_TIMEOUT_SECS` | 10 | How long one request may take before it counts as unanswered; at most 120 |

One question to the directory tries up to three hosts in turn, and all of it,
the wait for a turn included, ends within twice the request timeout: a host
after the first is asked only while some of that is left, so slow first hosts
can leave the last one unasked. The routes that ask it allow that much on top
of `WAVEFLOW_REQUEST_TIMEOUT_SECS`, so the route never ends the question first.
Each account may send the directory 200 questions an hour; a page or station
the server already holds costs none, so a person browsing never meets the
bound, and a script varying its search cannot have the server relay every one.

**What the server starts contacting.** `all.api.radio-browser.info`, for the
list of its mirrors, then those mirrors — each a name under
`.api.radio-browser.info` — over https, and only when somebody browses the
directory. Each request carries what was filtered or searched for and a
User-Agent naming this project; no redirect is followed, an answer over 1 MiB
is refused, and at most two requests run at once. The browser never contacts
the directory. [`privacy.md`](privacy.md) lists exactly what is sent.

**What an added station is.** The same station a typed one is: in the
account's list of at most 500, played by every client, Subsonic ones
included, and its image fetched once under `WAVEFLOW_REMOTE_ARTWORK`. The web
client marks an HLS station (`.m3u8`) in a browser that does not play HLS, and
a clear-text stream on a page served over https, rather than offering one it
cannot play.

**What it stores and logs.** Nothing on disk until a station is added; the
answers are held in memory. The log holds a verdict, such as a refused status
— never the request, which carries what was searched for.

## Switching podcasts on

**Off by default, and an upgrade leaves it off.**
[RFC-025](../rfcs/RFC-025-smart-playlists-and-podcasts.md) carries the reasoning;
[privacy](privacy.md) says exactly what is fetched and when.

```bash
WAVEFLOW_PODCASTS=on
```

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_PODCASTS` | off | The switch. Off, no feed is fetched, no episode downloaded, and `podcastRole` is false for everyone |
| `WAVEFLOW_PODCAST_REFRESH_INTERVAL_SECS` | 21600 | How often every channel is fetched again. `0` refreshes only when an administrator asks; anything below 300 is read as 300 |
| `WAVEFLOW_PODCAST_ALLOW_HTTP` | on | `off` refuses plain-http feeds and enclosures. Many enclosures are still served over http |
| `WAVEFLOW_PODCAST_MAX_FEED_BYTES` | 16777216 | The largest feed read |
| `WAVEFLOW_PODCAST_MAX_EPISODE_BYTES` | 1073741824 | The largest episode stored; may not exceed the quota |
| `WAVEFLOW_PODCAST_QUOTA_BYTES` | 21474836480 | What every stored episode may occupy together |
| `WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES` | 2147483648 | What the episodes one account that is not an administrator asked for may occupy, inside the quota. `0` leaves downloads to administrators |
| `WAVEFLOW_PODCAST_LISTENERS_QUOTA_BYTES` | 10737418240 | What the episodes such accounts asked for may occupy together, inside the quota. `0` closes their downloads too |
| `WAVEFLOW_PODCAST_FEED_TIMEOUT_SECS` | 20 | One feed fetch, redirects included |
| `WAVEFLOW_PODCAST_DOWNLOAD_TIMEOUT_SECS` | 1800 | One episode download |
| `WAVEFLOW_PODCAST_DIRECTORY_COUNTRY` | us | The storefront the podcast directory is asked about, two letters. Anything else stops the boot |

**Who manages them.** Administrators: they subscribe to a feed they paste,
refresh, download and delete, on the podcasts page or from any Subsonic
client, where `podcastRole` is true for them. Every account reads the channels
and plays what is stored.

**Who may have an episode downloaded.** Every account, since
[RFC-035](../rfcs/RFC-035-podcast-downloads-for-every-account.md), through
`/api/v2`, and on the podcasts page of the web client, which shows each
account the buttons the server says it may use and, to one that is not an
administrator, how much of its share its downloads take. Subsonic is unchanged, and
`downloadPodcastEpisode` stays an administrator's there. An account that is
not an administrator:

- asks only for episodes of **a channel the directory knows**. A channel you
  added by its feed address — a private feed, a paid one — is untouched by
  this: its episodes are downloaded when you ask and never otherwise;
- is held to its own share and to the share of all such accounts, the two
  settings above, to ten downloads an hour, and to two episodes waiting at
  once, ten for such accounts together;
- can give back the copy of an episode it asked for, which frees its share.
  It cannot delete an episode: that stays yours, and an episode you deleted
  does not come back through such an account.

Nothing is removed to make room: a full share or a full quota refuses.
`WAVEFLOW_PODCAST_ACCOUNT_QUOTA_BYTES=0` puts things back as they were before,
downloads for administrators only. One download runs at a time, and an
administrator's goes ahead of the others'. When it starts, the server
removes from `<data dir>/podcasts` its unfinished downloads and any episode
file no stored episode names, so do not keep files of your own under names
of that form there. It never forgets an episode because its file is
missing: a start with that folder's disk not mounted loses nothing. If a
stored episode's file is really gone, remove its download on the podcasts
page, or with `DELETE /api/v2/podcast-episodes/{id}/download`, and ask for
it again. The same rule means that **a database restored from a backup
older than the folder** has the files of episodes downloaded since removed
at its first start; they can be downloaded again. While a download is
removed its file is briefly called `<name>.aside`; a server killed at that
instant settles it at its next start, put back if the removal had not been
recorded and removed if it had. A release that does not have these
downloads does not know that name, so before going back to one, let this
server start once more after a crash, or restore the folder with the
database. A command line such as `database backup` sweeps nothing, and can be run beside
a running server without touching its downloads. A file that cannot be removed is
logged, and the request that asked for it to go answers `503`.

**The directory, and who may add from it.** With podcasts on, every account
can find a show by name or on the chart of
`WAVEFLOW_PODCAST_DIRECTORY_COUNTRY`, and **subscribe to it**
([RFC-034](../rfcs/RFC-034-podcast-directory.md)): the channel joins the
instance's one list, for everybody. There is no switch for the directory
alone. An account that is not an administrator is held to bounds an
administrator is not:

| Bound | Figure |
| --- | --- |
| Subscriptions an hour that contact anybody, failed ones included | 20 per account |
| Channels standing that one such account added | 50 |
| Channels standing that such accounts added, together | 250 of the 500 |
| Channels such accounts add in an hour, together | 60 |
| Feeds fetched at once for them | 2 |

Only an administrator removes a channel, so the 250 are what such accounts can
ever hold: the other half of the list stays an administrator's to fill.
**Subscribing downloads nothing.** An account that subscribes then asks for
the episodes it wants, within its share (see *Who may have an episode
downloaded* above). Where the shares are closed, it cannot listen to the show
until an administrator has had episodes downloaded, and the web client says
so where it subscribes. The directory is asked at most fifteen times a
minute for the whole instance, and at most six times a minute by one account;
past either, a search answers `429` with `Retry-After`.

**What is downloaded, and where.** Nothing on its own: an episode is fetched
when an account that may asks for it, one at a time, into `podcasts/` in the data
directory, named `<episode id>.<format>`. Only audio is kept — the format is
read from the file's first bytes. **Back the directory up with the rest of the
data directory** if you want the episodes back after a restore; otherwise they
can be downloaded again. Deleting an episode deletes its file, and a refresh
does not bring it back.

**A feed that cannot be reached** is marked on its channel with a word —
`unreached`, `http_404`, `address_refused` (it, or a redirect, pointed at a
private address), `invalid_feed` (not RSS or Atom, or it declared a DTD) — and
its episodes stay as they were. **What it logs**: counts and those words,
never a feed address — a private feed carries its token in its path or its
query string. For the same reason only administrators are shown a feed's
address; other accounts see at most its scheme and host.

## Podcast covers and station images

**On by default.** The server fetches the cover a podcast feed names, and the
image an account gives one of its radio stations, into the artwork store
(`artwork/` in the data directory), so the web client and Subsonic clients
show them as they show album covers — the browser never loads them from
their own host. [RFC-025](../rfcs/RFC-025-smart-playlists-and-podcasts.md)
carries the decisions; [privacy](privacy.md) says what is fetched and when.

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_REMOTE_ARTWORK` | on | `off` fetches neither: an address is still stored, no image is fetched, and the images already stored stay shown |

**When.** A podcast cover only while `WAVEFLOW_PODCASTS` is on: when a channel
is subscribed, and on a refresh that finds the feed naming a cover it does not
hold — a new address, a failed last attempt, a file gone from the store, or a
copy older than a week. A station image once, when an account sets or changes
it, and only once the station is saved; saving the station again retries one
that failed. An account may have at most ten station images fetched an hour;
past that, a station is saved without its image until a later save. Never on a timer of its
own, never at boot, and never while anybody listens.

**Under which rules.** Those of the podcast fetcher: public addresses only,
checked before connecting and pinned, at most five redirects each checked
before it is followed, 10 MiB, and the bytes must be a JPEG, PNG or WebP —
a page of HTML is refused whatever it is labelled. A podcast cover may be
plain http only while `WAVEFLOW_PODCAST_ALLOW_HTTP` is on; a station image may
always be, as its stream may. **What it logs**: a verdict such as
`image over the size ceiling`, never the address.

## Being told a new version is out

The server can check `download.waveflow.app` for a newer version, shortly after
each start and then once a day, and
tell administrators, in the web client, when one is out
([RFC-028](../rfcs/RFC-028-update-check.md); [privacy](privacy.md) says what
is sent). By default it asks first: the first administrator who signs in after
the upgrade is asked whether it may, and the answer can be changed in
Settings › Administration.

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_UPDATE_CHECK` | `ask` | `on` checks without asking anyone; `off` never checks and asks nobody, for an instance that must not reach the internet on its own |
| `WAVEFLOW_UPDATE_URL` | `https://download.waveflow.app/server` | The folder holding `stable.json` and `beta.json`, for a fork that publishes its own; `https`, or plain `http` on a loopback address |

A server on a pre-release follows the beta channel, which every release moves,
so it hears of the stable version that follows it. The dialog can be dismissed
per version: the next release is announced again.

**What it stores.** One file per image, `<hash>.<format>`, beside the scanned
covers. The artwork sweep collects it once nothing names it: when the channel
or the station is deleted, or when the feed or the account names another
image.

## Completing albums from MusicBrainz

The server can look each album up on MusicBrainz and complete what a library's
files leave out
([RFC-032](../rfcs/RFC-032-musicbrainz-library-enrichment.md)). In this version
that is the genres of the tracks, the year, the date a record first came out, and
the credits of each track, which are kept beside the file's own and shown apart
from them in its properties, and a front cover for an album that has none, from
the Cover Art Archive. **No value is ever replaced**, from a file or from a
member, and no audio file is ever written. A cover found later in the files
takes the album's place of honour back from the one that was fetched.

Artists are compared once the albums are done, one request each as a rule
and three at most: an identifier the files carry, then one a matched album
credits, when MusicBrainz knows neither, and then the name. **Nothing is
applied to an artist on its own**, whatever `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`
says: two bands share a name, and the candidate waits under Maintenance ›
MusicBrainz › Artists until an owner or a manager accepts it, beside what tells
it from its namesakes and where it comes from: the files' own identifier, the
albums that credit it, or its name alone. The artists a matched album vouches
for can be accepted together. An accepted artist's page then shows what
MusicBrainz has of it: what tells it from its namesakes, where and when it
began, its genres.

Two switches are needed, and both start off. `WAVEFLOW_MUSICBRAINZ=true` allows
the feature on the server. Then an owner or a manager enrols a library in
Maintenance › MusicBrainz, which is what lets its album titles and artist names
leave.

**Nothing is filled without being accepted.** Each album is compared with a
release and waits on that page, the sure ones apart from those to check: accept
it, refuse it, or accept every sure one at once. The server then looks each up
again and applies them one after another, at the pace below. What was filled can
be undone, album by album, at any time, the enrichment switched off included.
`WAVEFLOW_MUSICBRAINZ_AUTO_APPLY=true` applies the sure ones without asking,
those that already waited included, in every enrolled library. It is off because
a sure match can still be wrong, above all when a library holds one track of a
record that came out in several forms. An album whose files date it from before
the record came out is not sure when it is compared, and waits to be checked.

Taking a library out stops the requests about it from the next album on, drops
the answer in flight and the albums accepted whose turn had not come, and keeps
what was recorded and filled.

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_MUSICBRAINZ` | `false` | The switch for the instance. Even on, a library is enriched only once its owner or a manager enrols it |
| `WAVEFLOW_MUSICBRAINZ_FIELDS` | `genres,dates,covers,credits` | Which fields may be filled, a comma-separated subset; an unknown name or one given twice refuses to start. Putting `covers` back after leaving it out has the albums applied meanwhile asked for theirs on the next pass: one or two questions to the archive each, and the image's download when it has one. After five albums in a row whose cover could not be had, because the archive did not answer or because the image could not be written to the store, a pass asks for no more covers; the albums left wait for the next pass, which starts as any does: at boot, after a scan, when a library is enrolled, or when an owner or a manager asks for one. Putting `credits` back after leaving it out gives the albums applied meanwhile their credits, one request each, on the next pass |
| `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY` | `false` | Whether a match that leaves no doubt is applied without asking |
| `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS` | 15 | How long one request may take before it counts as unanswered; at most 120 |

The server identifies itself to MusicBrainz as `WaveFlowServer/<version>` with
this project's address, and sends at most one request every 1.1 seconds, for
every library together, as the service asks. With `WAVEFLOW_WORKERS` on, the
same client is built for approving a worker's job ([External
workers](#external-workers)); that alone enrols nothing and starts no pass.

**When it runs.** At start, when a scan finishes, when a library is enrolled,
and when an owner or a manager asks for it (`POST …/enrichment/run`). It starts
no album while a scan runs, and libraries take turns, one album each. An album
is asked about once, once more when it is accepted, then again only when
something the comparison reads has changed — its title, its artist, a track
added, removed or corrected, or a year that now agrees or disagrees with a
release still waiting — or thirty days after MusicBrainz had nothing for it.

**How long it takes.** An album costs one to six requests, two or three in the
usual case, so a library of ten thousand albums takes most of a day the first
time. Stopping the server loses nothing: it goes on from the albums not compared
yet.

**When MusicBrainz does not answer**, the pass ends after five failures in a
row and marks no album. What was left waits for the next of the moments above,
where the albums that failed come after those of every library that did not.

The status says `unreachable` when MusicBrainz looks down: five albums in a row
failed that had not failed before, or the first one did with nothing answered
yet. Albums that fail every time can end a pass too, but they leave
`unreachable` as it was, and any answer clears it.

**Enrich on one side.** The desktop app has the same engine. Run at home against
a server in the same home, both leave from one address and together ask twice as
often as MusicBrainz allows; it then slows both down.

## External workers

A worker is a program you run beside the server, which calls it to do work the
server does not do itself ([RFC-033](../rfcs/RFC-033-external-workers.md)).
Register each one in Settings › Administration › Workers: the server hands
you its token once, starting with `wfw_`, and keeps only its hash. Give it to
the worker as its configuration says; lost, it is replaced with **New token**,
which stops the old one at once, as disabling or deleting the worker does.

| Variable | Default | What it does |
| --- | --- | --- |
| `WAVEFLOW_WORKERS` | `false` | Mounts the routes a worker calls. Off, no worker can connect; the registry is still kept, so workers can be registered beforehand |

**What it grants.** Nothing by itself. The registry shows the software each
worker runs, the capabilities it declared that the server recognises, and when
it last connected; what a worker may do in a library is granted by that
library's owner or a manager, kind by kind, and a member may ask for a job of
a kind only once the library allows it. A worker can then claim, run and
report jobs, and hand files over to a library that grants it
`library:deliver` and accepts uploads; a report of success names the files it
delivered, and the server publishes them together. Jobs in progress when the
server stops keep their attempt: on boot, every lease is renewed from the
moment the server is back.

**Where a library decides.** In the web client, under Maintenance › Requests,
for the library's owners and managers, whether or not they administer the
server. Three things are set there. *Asking for records*: off, as every
library starts; each request waiting for an approval; or queued at once when
the request names its edition. *Workers in this library*: one tick for each
thing a worker declared, none ticked until somebody does; a release job needs
both "Fetch albums and other releases" and "Deliver files to this library".
A worker ticked for the first alone is handed no release: it could fetch the
record and not hand it over, so the job waits in the queue for a worker
ticked for both, and so it does while the library does not accept uploads.
A request that stays "queued" with a worker online is the sign of it.
And the jobs: approved with the edition to fetch, refused, stopped, and for a
publication that stopped, tried again or abandoned.

**Where a member asks.** On the Search page of the web client, once all of
this is true of the active library: asking for records is not off; the
library accepts uploads, since a worker's files arrive as a member's do; and
a worker that is enabled and has said `hello` under its current token is
granted both "Fetch albums and other releases" and "Deliver files to this
library", and declares both. Until then nothing is shown: a request would
wait for a worker that could deliver it, since a release is handed to no
other.

A search then ends with a section, *Not in your library?*. MusicBrainz is
searched for a record by its title, and by its artist to narrow it: the title
starts as what the member searched the library for, and nothing is sent until
they press the button. The records the library does not seem to hold each
have a *Request* button, which takes a note for whoever decides. "Seem to" is
a comparison of names, the title and one artist credit containing the other,
so a record set aside that way is said to be and can be listed all the same.
The request names the record and not an edition: the edition is chosen at
approval.

*My requests*, in the rail, lists what the member asked for in every library,
where each request stands, what was delivered and why one ended; a request
still under way is withdrawn there. The entry is shown where something can be
asked for, and to anybody who has asked before.

When no worker that could fetch a record has called the server in the last
five minutes, the section says that a request will wait: a worker at work
calls far more often than that, so the line means it is stopped or cannot
reach the server. A restart of the server forgets who called, so every worker
reads as offline until it calls again, which a waiting one does within thirty
seconds; the page asks again every minute.

**Approving reads MusicBrainz.** Approving a job that fetches a record names
its edition, and the server reads that edition from MusicBrainz to check it
belongs to the record asked for and to freeze its tracklist; with workers on,
the MusicBrainz client is built whatever `WAVEFLOW_MUSICBRAINZ` says. If
MusicBrainz cannot be reached, the approval says so and the job waits.

**So does choosing the edition.** The list an approver chooses from is a
search of MusicBrainz by the title and artist the request gave, kept to the
record's release group. MusicBrainz answers twenty-five releases at most, so a
record with more editions does not show them all: the approver pastes the
address of the release's page on musicbrainz.org instead. Every search takes
a turn of the one request every 1.1 seconds the whole server is allowed,
shared with approvals; one search runs at a time for an account.
An edition that is chosen is shown with its tracks before it can be
approved. If MusicBrainz could not be asked for them, the approval can still
be sent: it waits on MusicBrainz far longer than a lookup does.

**Files a worker hands over.** They arrive under the library's
`.waveflow-managed/.delivery/` folder and stay there, staged, invisible to the
catalogue and to every scan, until the job publishes them. They count against
the library's upload quota (`WAVEFLOW_UPLOAD_LIBRARY_QUOTA_BYTES`) as a
member's do, and one job delivers ten gibibytes at most. When the attempt that
staged them ends — a report, a lease run out, a cancellation, a grant
withdrawn, a worker disabled — they are deleted at once, and the job sweep
deletes every fifteen seconds whatever could not be then. So are they when
the library withdraws `library:deliver`, and when it is deleted. While a
worker's files wait in a library, its path cannot be changed: cancel the job,
or let it finish, first.

## A music folder under SELinux

On Fedora, RHEL and their relatives, SELinux keeps a container away from any
host folder that does not carry the container label. Podman, and Docker when
its daemon runs with SELinux enabled, then answer *Permission denied* on
`/music` whatever its Unix permissions say, and the scan fails at the library
root. Docker as Fedora ships it does not enable SELinux, and needs nothing.

Mount the folder with a lowercase `z`:

```bash
podman run -d --name waveflow \
  -p 4533:4533 \
  -v waveflow-data:/data \
  -v /path/to/music:/music:ro,z \
  ghcr.io/instazdll/waveflow-server:2.6.0
```

or `- /path/to/music:/music:ro,z` in a compose file. The two compose files in
this repository spell the mount out in full, so there it is one more key:

```yaml
      - type: bind
        source: ${WAVEFLOW_MUSIC_PATH:?set WAVEFLOW_MUSIC_PATH in .env to the folder that holds your music}
        target: /music
        read_only: true
        bind:
          selinux: z
```

The engine relabels the folder and everything under it on start, which takes a
while on a large library the first time; no file's content is touched. Mind
what the label replaces:

- an uppercase `Z` labels the folder for this one container alone (or this
  one Podman pod, whose containers share a label), so no container outside it
  can read it;
- either one replaces the label the folder had, so a folder Samba already
  shares, for instance, stops being readable by Samba. Never point it at a
  system folder or the whole of `/home`.

The `waveflow-data` volume is the engine's own and is labelled already.

## The account the container runs as

The server does not run as root in the image, unless `WAVEFLOW_UID=0` asks
for it (see below). The container *starts* as root,
gives the data directory to the account `waveflow` (uid and gid 4533), and
only then starts the server, as that account. Nothing needs configuring for a
named volume, which the image prepares itself; the hand-over is for a data
directory the host provides: Home Assistant's add-on folder, a NAS share, a
bind mount made by root. Up to 2.2.1 the image started as 4533 directly, and
in such a folder it stopped at once on *unable to open database file*.

- **Each start** changes the owner of whatever under `WAVEFLOW_DATA_DIR` is not
  already the account's, and nothing else: the second start walks the folder
  and changes nothing. A symbolic link keeps pointing where it did and what it
  points at keeps its owner; a file with a second name (a hard link) is left
  as it is, since the server never makes one and it could be a file of root's;
  the music folder is never touched.
- **A mount inside the data directory** (music mounted on `/data/music`, a
  volume of its own for the transcode cache) is left as it is, mount point
  included, and named in the log: its files belong to the host. It has to be
  writable by the account already if the server writes there.
- **Nothing is handed over through a link, nor `/`.** When `WAVEFLOW_DATA_DIR`
  is `/`, goes through a symbolic link, or a directory above it is not root's alone (a data
  directory set inside another folder the account can write in), the container
  says so and starts without changing any owner. The default `/data` is
  neither.
- **`docker exec waveflow waveflow-server …`** runs as the account too, though
  `docker exec` itself is root: the `waveflow-server` on the image's `PATH`
  steps down before it runs. A scan started from the command line therefore
  leaves no file behind that the server could not replace.
- **Another account.** Where the files must belong to an account of the host,
  a NAS user for instance, name it with `WAVEFLOW_UID` and `WAVEFLOW_GID`
  (both 4533 by default). `0` keeps root, which suits rootless Podman: there,
  the container's root is the user who started it.
- **`--user`** (or `user:` in a compose file) skips all of this. The server
  runs as the account given, and the data directory has to be writable by it
  already.

On a share that refuses `chown`, NFS with root squashed or SMB, the container
says it could not hand the folder over and starts anyway; if the account
cannot write there, the server's own error follows.

## Scanning

A scan reads only what changed. A file whose size and modification time are
the ones the catalogue holds, with its `.lrc` and `.txt` lyrics sidecars
unchanged too, is skipped from a `stat` alone, without being opened, so a
rescan of an unchanged library costs a directory walk and not a read of every
byte. The first scan after upgrading to this version reads every file once, to
record what the next ones compare. [RFC-018](../rfcs/RFC-018-incremental-scan.md)
carries the reasoning.

A file rewritten in place with both its size and its modification time kept is
therefore not noticed by an ordinary scan. To have every file read again:

```bash
waveflow-server database rescan-full
```

The next scan of every library then skips nothing, and the request is spent.

A folder the scan cannot read, such as wrong permissions or an unmounted share,
is reported in the scan's errors with its path relative to the library, and
the scan goes on. The tracks under it are left as they are, not marked missing,
so a folder that is briefly unreadable does not make its albums vanish and come
back. Only the library root itself failing to open fails the scan.

[RFC-021](../rfcs/RFC-021-library-lifecycle-and-scan.md) carries the reasoning
for everything below.

### What a scan files

The Folders page shows a tree of filed folders that exists in the database
only: nothing on disk is made, moved or renamed for it. Every scan that
completes fills it
([RFC-036](../rfcs/RFC-036-received-files-filing-and-duplicates.md) decisions
2 and 3):

- a track that is in no filed folder goes into one that mirrors the folder
  it sits in on disk, made if it is missing. A track somebody filed is never
  moved, and a filed folder renamed or moved keeps receiving its disk
  folder's new tracks;
- a file received from a client, which sits under `.waveflow-managed` and
  has no folder to mirror, goes where its album's other tracks are filed
  when they are all in one folder, and otherwise under `<album
  artist>/<album>`. One with no album stays in **To sort**. A file uploaded
  is filed the same way as soon as it is received.

So an existing library is filed at its first scan after the upgrade, and a
track taken out of its folder is filed again by the next one. To sort a
library by hand, untick **File after each scan** under **Settings →
Administration → Name, folder and deletion**; its owner may also send
`{"file_from_disk": false}` to `PATCH /api/v2/libraries/{id}`. The Folders
page then offers **File by disk folders** again, which runs the first of the
two passes once, on request. A filing that fails is a warning in the log and
costs the scan nothing.

### One row for a track the library holds twice

A library ends up with the same track in two files more often than it seems:
the album an operator filed and the copy of it a desktop client sent, or a
FLAC beside the MP3 it replaced. The server shows one row for them wherever
music is browsed
([RFC-036](../rfcs/RFC-036-received-files-filing-and-duplicates.md) decisions
4 to 6), on the web client, the native API and the Subsonic façade alike.

Two files are versions of one track when they are in the same library, their
tags put them on the same album and name the same track of it, and their
durations are within three seconds. "The same track" is the track spec,
`WAVEFLOW_PID_TRACK`, whose default reads the MusicBrainz recording
identifier, or failing that the disc, the number and the title. An instance
that set a spec naming less than that groups more inside an album, and the
duration is then all that stands in the way.

The one that is shown is the best the library has: lossless before lossy, and
a lossless file the quality analysis measured as carrying a lossy signal
counts as lossy; then the higher sample rate and bit depth, or the higher
bitrate; then a file filed on disk before one under `.waveflow-managed`; then
the older. A new file of equal quality never takes the place of the one
people already play.

An owner or a manager of the library can overrule that order: pinning a
version, from `PUT /api/v2/tracks/{id}/preferred`, makes it the one that is
shown until the pin is taken off or another version of the group is pinned:
of two pins in one group, the one made last stands, and the other is kept
for the day the first is taken off.
`GET /api/v2/libraries/{id}/duplicates` lists the groups a library holds,
marking those whose files are the same bytes at two paths. It is paged, a
hundred groups at a time unless `limit` says otherwise: read `total`, and
ask again with `offset` until every group has been read.

A manager may delete one version from that page, and only one the server
received: a file under `.waveflow-managed`, while its track has another
version (`DELETE /api/v2/tracks/{id}/file`). The track goes at once, with
the favourites, ratings and playlist entries set on it, and is not restored;
its file goes right after. A disk that refuses, or is not mounted then,
keeps the file for a later try: at each pass of the upload sweeper and when
the server starts. A disk that never answers holds that one removal and
nothing else: the file is removed outside the server's one writer, so the
other libraries, and that one, go on being written. While that try is pending, a scan does not index the file
again. Before it removes anything the server reads the file: one whose bytes
are no longer those its name says, or that has become a link, is left where
it is, with a warning in the log, and the try is given up. A file left that
way is the operator's again, and the next scan indexes it like any other it
finds. Moving a library's root is refused while a member's
upload to it is open, and deleting an account is refused while one of its
uploads is being written or committed, or if one was opened while the
deletion was removing its files; both are asked again a moment later.

Nothing else is deleted, moved or merged. Every file still plays by its own id, a
playlist that holds a version plays that version, and a favourite or a rating
stays on the file it was set on. The groups are worked out again at the end
of each scan, when a file is received or measured, and at every boot, which
is also when an upgraded server first draws them: the song counts of some
albums drop on that boot, by the duplicates they were counting.

Two albums stay two albums: the same record under two MusicBrainz release
identifiers is not grouped, nor, for files that carry no release identifier,
under two titles or two album artists. Two files that carry the same release
identifier are one album whatever their titles say, and their tracks can be
versions of each other.

### What a scan leaves out

Some folders are never scanned, whatever else says: anything whose name begins
with a dot (hidden folders and files, `.Trash-*`, the `._` files a Mac leaves
on a share), `@eaDir`, `#recycle` and `#snapshot` (Synology), `$RECYCLE.BIN`
and `System Volume Information` (Windows), and `lost+found`. The one exception
is `.waveflow-managed` at the library root, where received files land.

The server's own folders are never scanned either: the data directory, the
folders of the database and the instance key when they are elsewhere, and the
artwork, transcode cache, canvas and podcast folders. A library root may not
hold one of them, so creating or moving a library at `/`, or at a folder above
`WAVEFLOW_DATA_DIR`, is refused. A library *inside* the data directory is
allowed and scanned as any other; only the server's folders beside it are left
out. Point a library at the music itself — in the
Docker image, `/music`. A library registered at such a root by an earlier
version still works, without those folders, and every scan of it logs a
warning naming the root to move. A followed link into one of them is skipped,
from inside the root or through `WAVEFLOW_LINK_ROOTS`, and so is a folder of
theirs reached through a link to a folder above them. A library whose root
*is* one of them fails its scans until it is moved.

To leave out more, put a **`.waveflowignore`** file in any folder. Its syntax is
`.gitignore`'s and applies to that folder and below:

```text
# no live recordings, no demos anywhere, no AAC except this one
/Live/
**/demos/
*.m4a
!Keep me.m4a
```

As in git, a folder that is left out is not entered, so a `!` cannot bring back
something inside it.

An **empty** `.waveflowignore` leaves out the whole folder it sits in, as an
empty `.ndignore` does in Navidrome — except at the library root, where it
leaves out nothing. A file the scan cannot use (unreadable, over 64 KiB, or
holding a pattern it rejects) makes its folder count as unreadable: reported in
the scan's errors and left as it is. At the library root, it fails the scan.

**What you leave out is treated as gone.** A track whose file becomes excluded
turns unavailable at the end of the scan, exactly as if the file had been
deleted, and comes back under the same identity when the rule is removed. The
scan's `excluded` counter says how many entries were left out.

### Music videos

A track's music video is a video file named like the track, its extension
aside and case ignored. Put it beside the track, or in a folder called `Clips`
beside it ([RFC-029](../rfcs/RFC-029-track-music-video.md)):

```text
Album/
  01 Song.flac
  01 Song.mp4          ← this track's clip
  Clips/
    02 Other.webm      ← 02 Other.flac's clip
  02 Other.flac
```

The rule is the desktop app's, so a library it plays from its own disk and the
same library on this server show the same clips. The containers are `mp4`,
`m4v`, `mov`, `webm` and `mkv`, tried in that order when a track has several,
and the content is checked: an `mp4`, `m4v` or `mov` must hold a moving
picture. A `webm` or `mkv` is only checked for its header, as on the desktop.
A video `.mp4` with no track of its name is a track itself, and its own clip.

The scan records the link and serves the file as it is: nothing is transcoded,
remuxed or written beside it. Clients play it through the native API; the
Subsonic façade does not offer it.

**A video `.mp4` beside its song is not a track.** An `.mp4` is an audio
extension, so earlier versions indexed such a clip as a second track whose
sound was the clip's. The next scan after upgrading leaves it out, and that track
goes as a deleted file does, with whatever was recorded on it. An audio `.mp4`
always stays a track.

To keep clips off the server, put them where the scan does not go: a
`.waveflowignore` line `Clips/` leaves out every `Clips` folder. A `Clips`
folder the scan cannot read keeps the links it held.

### Symbolic links

By default a scan does not follow symbolic links. It no longer skips them in
silence: each one is counted in the scan's `skipped_links` and logged by its
path in the library. To follow them, per library:

```bash
waveflow-server library set-links --actor admin --library-id <uuid> --follow
```

Only a library whose links setting is on follows any link, and a followed link
must resolve **inside that library's root, or inside a folder listed in
`WAVEFLOW_LINK_ROOTS`** (below), and **never into another library's root**. A
link whose target is anywhere else, is broken, or loops back to a folder above
it is skipped and counted. A file inside the root that links lead to is one
track, stored under the file's own path, however many links name it. A link
farm whose files live in the same tree works best with the files' folder
excluded from the direct walk:

```text
/music/.waveflowignore     /store/
/music/store/…             the files
/music/Artist/Album/…      links into ../../store/
```

A link farm whose files live outside the root, such as a beets `link: yes`
import into a separate folder, is followed only into the folders you name in
**`WAVEFLOW_LINK_ROOTS`**. Give absolute paths, separated as `PATH` is (`:`
on Linux, `;` on Windows), for example
`WAVEFLOW_LINK_ROOTS=/srv/beets/library`. The setting applies to every library
whose links setting is on, so name only folders whose files the members of
every such library may hear.

A link that resolves into **another library's root** is skipped, even inside a
named folder. A stored path that has come to resolve there since its scan is
refused when it is played. No link shows one library's files to another
library's members.

The named folders are resolved again at every scan and every stream. A mount
that appears after the server starts is honoured from the next scan. A mount
that disappears no longer resolves: at a scan, links into it are skipped and
counted; when a track stored through one is played, it is refused.

A file reached through such a link is stored under the path the scan reached
it by, and only once, however many links name it. Without the variable, make
the library root a common ancestor of the links and their files, or add the
files' folder as a library of its own.

### Missing files

A track whose file is gone stays in the catalogue, unavailable, with its
favourites, playlist entries and plays, so a share that comes back brings it
back whole. Until then it is out of every listing and search, and refuses a new
favourite, rating, bookmark or play (Subsonic error 70, `404` natively); a
queue saved with it is saved without it. An album whose files all went
disappears the same way, and comes back with them under the same identifier.
Owners and managers see the missing tracks on the **Missing files** page,
which says for each what a purge would take; the CLI lists them too:

```bash
waveflow-server library unavailable --actor admin --library-id <uuid>
waveflow-server library purge --actor admin --library-id <uuid> --all
waveflow-server library purge --actor admin --library-id <uuid> --track-id <uuid>
```

**A purge can be taken back for a week.** It takes the tracks out of the
missing files at once and keeps their rows for **`WAVEFLOW_PURGE_GRACE_HOURS`**
(168 by default); until then the page lists them as purged and restores them,
and so does the CLI:

```bash
waveflow-server library restore --actor admin --library-id <uuid> --all
```

A file that comes back within the window restores its track by itself. Once
the window has passed, an hourly pass deletes the tracks and everything that
hangs off them for every member — playlist entries, favourites, ratings, plays,
queue entries, corrections, lyrics — and the albums and artists left with
nothing; each account's sync journal is told what it lost, so a device drops
it at its next pull. A file that comes back afterwards is a new track. Set
`WAVEFLOW_PURGE_GRACE_HOURS=0` to delete at once, as purges did before there
was a way back. Only tracks still missing when the purge runs are taken, and a
purge waits for no scan: it answers that the library is busy instead.

To purge on a schedule, set **`WAVEFLOW_UNAVAILABLE_RETENTION_DAYS`**: once an
hour, tracks missing for longer than that are purged, behind the same grace
window. It is off by default, because a share that stays unmounted for a week
is not a deletion.

### Renaming, moving and deleting a library

From the administration page, or:

```bash
waveflow-server library rename   --actor admin --library-id <uuid> --name "Lossless"
waveflow-server library set-path --actor admin --library-id <uuid> --path /mnt/music
waveflow-server library delete   --actor admin --library-id <uuid> --confirm "Lossless"
```

**Moving** points the library at a new folder and scans it. Tracks are matched
by their path inside the library, so a tree moved intact keeps every identity,
favourite and playlist entry. The owner of a library may rename it; moving it,
its links setting and deleting it are an administrator's.

**Deleting** removes the library from the catalogue for every member — its
tracks, albums and artists with everything that hangs off them, its scans,
folders and memberships — and nothing from the disk. `--confirm` must be the
library's current name. None of these runs while the library is being scanned.

### Watching for changes

The server watches every library folder and scans a library once its changes
have been quiet for `WAVEFLOW_WATCH_DELAY_SECS` (10 by default); a copy that
never pauses is still scanned every thirty delays. The periodic scan stays as
the safety net — **as long as `WAVEFLOW_SCAN_INTERVAL_SECS` is not `0`**, which
turns it off and leaves only the scan at boot. Set `WAVEFLOW_WATCH=false` to
turn watching off everywhere, or switch one library off — from its settings on
the administration page, or with
`waveflow-server library set-watch --actor admin --library-id <uuid> --watch false`.

In a library that does not follow links, a watched change scans **only the
folders it happened in**: the scan reads those folders as a full one would,
ignore files above them included, marks missing only what it walked, and moves
no track it did not look for onto a file it found — a file moved in from a
folder no event named arrives as a new track, and the next full scan settles
the rest. A change at the library's root, a queue overflow, more than 64
folders at once, or a library that follows links, scans the whole library.

**Do not count on it for network mounts.** NFS and SMB report the changes this
machine makes and usually not those another machine makes, so a library on a
share is found up to date at the next periodic scan — and with the interval at
`0`, not before the server restarts. Keep the interval on for any library on a
share. A folder that cannot be watched is logged once and left to the periodic
scan, with the same condition. On Linux, a large library can exhaust the
inotify watch limit; raise it with `sysctl fs.inotify.max_user_watches=524288`
(and in `/etc/sysctl.d/` to keep it), or the library falls back to the periodic
scan.

## Receiving files

A library takes no uploaded file until an administrator opens it, under
**Settings → Administration → Name, folder and deletion**, with **Accept
uploads**, or from the command line:

```bash
waveflow-server library set-uploads --actor admin --library-id <uuid> --accept
```

Untick it, or run the command without `--accept`, to close the library again.
Both write the same entry to the audit log. Once it is open, its
owners and managers may upload to it. Received files are written under
`.waveflow-managed` at the library's root, so the folder must be writable by
the server: in a container, mount it without `:ro`.

**The server tries the folder before it opens the library.** Ticking **Accept
uploads** makes `.waveflow-managed` if it is missing, then writes and removes a
file in it. Neither the root nor that folder may be a symbolic link. If that fails the change is refused (`422 library_not_writable`)
and the library stays closed, rather than every transfer failing later. Moving
an open library to another folder tries the new one the same way. The two
usual causes:

- **a read-only mount**: `:ro` on the volume, or a share exported read-only;
- **a folder owned by another account** than the one the server runs as. In
  the image that is `WAVEFLOW_UID` and `WAVEFLOW_GID`, 4533 unless you set
  them: either give that account the right to write at the library's root, or
  set the two variables to the account that owns the share. A
  `.waveflow-managed` folder that is already there must be that account's to
  write in as well: one made by hand, or by a command run as root, is refused
  like a root that is.

The command line does not try the folder, when it opens a library or when it
moves an open one: it is often run as another account than the server's
(`docker exec` is root), which would prove the wrong thing and leave a folder
the server cannot write in.
A library opened that way, or whose folder changed hands since, is tried when
the server starts, and a folder that cannot be written is a warning in the log
naming the library. The library is left open: fix the folder, and nothing else
needs doing.

These limits apply to every library:

| Variable | Default | What it bounds |
| --- | --- | --- |
| `WAVEFLOW_UPLOAD_MAX_FILE_BYTES` | 1073741824 | The largest single file; may not exceed the quota |
| `WAVEFLOW_UPLOAD_LIBRARY_QUOTA_BYTES` | 53687091200 | What received files may occupy in one library, open sessions included |
| `WAVEFLOW_UPLOAD_CHUNK_BYTES` | 4194304 | The fragment size clients are told to send; may not exceed the largest file |
| `WAVEFLOW_UPLOAD_BATCH_LIMIT` | 200 | How many files one negotiation may offer |
| `WAVEFLOW_UPLOAD_SESSIONS_PER_USER` | 4 | Sessions one account may hold open at once, across libraries |
| `WAVEFLOW_UPLOAD_SESSION_TTL_SECS` | 86400 | How long an untouched session survives |

A combination the rules above refuse stops the server at boot.

## Levelling a Subsonic transcode

Most Subsonic clients apply ReplayGain themselves. For those that cannot, set
**`WAVEFLOW_SUBSONIC_REPLAYGAIN`** to `track` or `album` (`off` by default):
a Subsonic `stream` that is transcoded anyway then carries the track's gain,
with the album's or the track's as the fallback and never raising a peak past
full scale. A client may ask for itself with `replayGain=off|track|album` on
`stream`. The original file is never re-encoded for it: a request for the
original is served as it is.

## Older Subsonic clients

Some older clients misread the fields OpenSubsonic added. DSub, for one,
collects every `<artist>` element in an answer, including those nested inside a
track's credits, and then shows a composer as a starred artist. The clients
named in **`WAVEFLOW_SUBSONIC_LEGACY_CLIENTS`** are answered in plain Subsonic
1.16.1 instead, without credits, artist arrays, ReplayGain or any other
OpenSubsonic field, and their XML is sent as `text/xml` rather than
`application/xml`, errors included: DSub recognises an error in place of a
stream only by that type. Give client names separated by commas, as the
client sends them in its `c` parameter; the comparison is exact, case included.
The default is `DSub`, as in Navidrome. Set it empty to answer every client in
full, or add a client that shows the same kind of confusion.

## Turning the Subsonic API off

An instance used only from the web client and the desktop app has no use for
the Subsonic façade. Set **`WAVEFLOW_SUBSONIC_ENABLED=false`** (it is `true`
by default) and the server stops serving it
([RFC-031](../rfcs/RFC-031-oidc-sign-in.md), decision 8):

- `/rest/*` is not mounted, and answers the JSON `404` of any unknown API
  path. Every Subsonic app is refused, whatever password or key it holds;
- no Subsonic password is read or set: the routes that would do it, an
  account's own and the administrator's, answer `409 subsonic_disabled`, and
  the settings say that the Subsonic API is turned off.

The passwords already stored stay in the database, unused, and work again if
the variable is set back. To remove them for good, revoke them with
`waveflow-server credential` before turning the façade off, or after it,
since the command line is not affected.

## Inside Home Assistant (ingress)

The Home Assistant app can show the web client in Home Assistant's own
sidebar, reached through Home Assistant's address and sign-in
([RFC-030](../rfcs/RFC-030-home-assistant-ingress.md)). The app turns it on;
nothing here is for a server that is not a Home Assistant app.

| Setting | What it does |
|---|---|
| `WAVEFLOW_INGRESS_BIND=0.0.0.0:8099` | Opens a second listener for Home Assistant's ingress. Unset by default, and then there is none. Port 4533 is unchanged and stays the Subsonic apps' and the browser tab's. |
| `WAVEFLOW_INGRESS_PEERS` | Who may connect to that listener, addresses or CIDR blocks. `172.30.32.2` by default, the Supervisor's address; every other connection is dropped as it arrives. |

Only requests on that listener read `X-Ingress-Path`, the prefix Home Assistant
serves the app under; port 4533 never does, so a client that sends the header
there changes nothing. In the panel you sign in with your WaveFlow account, not
with Home Assistant's.

Three things are not available in the panel, and the page says so:

- **Offline listening.** No service worker is registered under the prefix.
- **Linking Last.fm.** Last.fm sends you back to `WAVEFLOW_PUBLIC_URL`, outside
  the panel: link it from the server's own address. ListenBrainz and Maloja
  link in the panel.
- **Making a share without a public URL.** A share's link is built from
  `WAVEFLOW_PUBLIC_URL`. With it unset, the panel cannot make one, since its
  link would open a page of Home Assistant's; with it set, shares work as
  anywhere else.

Every client in the panel reaches the server from the Supervisor's address. A
sign-in there is counted under the browser's address instead, which Home
Assistant writes into `X-Forwarded-For`, so one user's wrong guesses do not
hold back another's (see *Sign-in attempts are limited per client*). When Home
Assistant is itself behind a reverse proxy, that address is the proxy's: name
the proxy in `WAVEFLOW_TRUSTED_PROXIES`, through the app's options, and the
server walks past it to each browser, as it does behind a proxy of its own.

## Offline listening in the web client

The web client registers a service worker, `/sw.js`, that keeps its own shell
and built files so it opens without a network, and the tracks a listener keeps
from a track's menu, which play from the **Offline** page. It never keeps an
API, Subsonic or share answer, a token or a stream ticket's address: a kept
track is fetched once through a ticket and stored under its id, in that
browser only, for the account that kept it: signing out deletes the copies,
and another account signing in on the same browser deletes the previous one's
before it sees them. Nothing needs configuring; a proxy must simply serve `/sw.js`
from the same origin as the client, which it does already.

## A server started from a standalone download

The standalone archives ([plan](../plans/standalone-download-plan.md)) carry a
`laptop.env` beside the executable, read at startup without overriding the
environment, which sets `WAVEFLOW_LAPTOP=true`. Laptop mode moves two
defaults, each only while its own variable is unset: the data directory
becomes the system's application-data folder (`%LOCALAPPDATA%\WaveFlow Server`,
`~/Library/Application Support/WaveFlow Server`, or
`$XDG_DATA_HOME/waveflow-server`, falling back to `~/.local/share`), and the
transcode cache is capped at 2 GiB. Before the boot touches the database it
checks the port: a WaveFlow already answering `/health` there makes the new
process print its address, open the browser on it and exit; anything else
refuses to start. It also prints a one-line banner and, without
`WAVEFLOW_PUBLIC_URL`, says which address the network can use instead of
warning about the setting.

Once listening, it opens the default browser on its address (through
`rundll32`'s URL handler on Windows, `open` on macOS, `xdg-open` elsewhere; a
failure is a warning in the log, never a reason to stop). What it opens while
setup is open depends on whether the token can be handed over, which takes
Windows or macOS, which keep a process's command line from other accounts, and
a server listening on the address it opens:

- Handed over: the sign-in screen with the setup token in the URL fragment,
  `/login#setup-token=…`. A browser never sends a fragment, so the token is in
  no request line and none of the server's traces, and the sign-in screen moves
  it into its field and out of the address bar. A token the server drew stays
  in its file, which still works.
- Not handed over, on Linux or a BSD, or bound to `0.0.0.0` or `[::]`: the bare
  address. Type the token in yourself, the content of `<data>/setup-token`, or
  the value of `WAVEFLOW_SETUP_TOKEN` when it is set.

A second copy opens the running one's bare address, without the token: what
answers `/health` on the port is not proof enough to hand it over.
`WAVEFLOW_LAPTOP_OPEN_BROWSER=false` turns the opening off; outside laptop mode
the variable is read and refused when misspelt, but no browser is ever opened.

A machine that records the command line of every process it starts keeps the
token too: Windows' process-creation event 4688 once command lines are
included, Sysmon, or an endpoint agent on any platform, readable by whoever
reads those logs. The token creates the first administrator until setup
succeeds, for anyone who can reach the server: the machine itself on the
default `127.0.0.1`, its network too on an explicit LAN address. On such a
machine, set `WAVEFLOW_LAPTOP_OPEN_BROWSER=false` before the first start and
paste the token yourself — the value of `WAVEFLOW_SETUP_TOKEN` when it is set,
the content of `<data>/setup-token` otherwise — or finish setup at once, which
closes it.

An installed server never needs it, and no default changes without it. To move
a laptop install onto a server, copy its data folder whole — the database and
the instance key only work together — and point `WAVEFLOW_DATA_DIR` at it.

## Probes

| Path | Answers |
| --- | --- |
| `/health` | The process is up |
| `/ready` | The database is open and migrated |

On the host itself, `waveflow-server health` asks `/ready` for you, at the
address `WAVEFLOW_BIND` names — on the loopback of the same family when the
bind is `0.0.0.0` or `[::]`. It prints nothing and exits 0 when the answer is
the probe's own 200, and prints one line and exits 1 otherwise: a refused
connection, another status, a 200 from something other than WaveFlow, or no
answer within three seconds. It reads the same settings as
`serve` and never opens the database, so it is safe to run beside the server.
The Docker image's `HEALTHCHECK` is this command, which is why the image needs
no curl; a compose file or an orchestrator that declares its own check can use
it the same way:

```yaml
healthcheck:
  test: ["CMD", "waveflow-server", "health"]
```

Logging is `tracing` with `RUST_LOG`; set `WAVEFLOW_LOG_FORMAT=json` in
production. Traces record `uri.path()` only — never headers, query strings,
tokens or passwords — with share tokens and stream tickets redacted.
