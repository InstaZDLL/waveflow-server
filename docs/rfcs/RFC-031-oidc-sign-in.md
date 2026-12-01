# RFC-031 — Signing in through an OpenID Connect provider

- **Status**: Proposed
- **Implemented by**: four pull requests, in this order.
  [#476](https://github.com/InstaZDLL/waveflow-server/pull/476) is the first:
  the origin of sessions and codes and its `legacy` migration (decision 7),
  and `WAVEFLOW_SUBSONIC_ENABLED` (decision 8).
  [#477](https://github.com/InstaZDLL/waveflow-server/pull/477) is the second:
  signing in through the provider alongside a password (decisions 1 to 4, 6,
  10 to 12). [#479](https://github.com/InstaZDLL/waveflow-server/pull/479) is
  the third: the links between accounts and identities (decision 5).
  [#483](https://github.com/InstaZDLL/waveflow-server/pull/483) is the fourth:
  the provider-only mode (decision 7's table, setup and switch). Signing out
  of the provider too, decision 13, was added after them for
  [#489](https://github.com/InstaZDLL/waveflow-server/issues/489), by
  [#491](https://github.com/InstaZDLL/waveflow-server/pull/491). The *Status*
  field above never flips in this project; this line is the one that says
  what is running.
- **Date**: 2026-11-28
- **Authors**: the WaveFlow project
- **Requested in**: [InstaZDLL/WaveFlow#1188](https://github.com/InstaZDLL/WaveFlow/issues/1188)
- **Depends on**: [RFC-002](RFC-002-waveflow-server-v2.md) (local accounts,
  the web session, its cookies and its origin check, the dedicated Subsonic
  password, the native clients' Authorization Code + PKCE),
  [RFC-017](RFC-017-sign-in-hardening.md) (the sign-in limiter),
  [RFC-019](RFC-019-exposure-hardening.md) (the setup token),
  [RFC-030](RFC-030-home-assistant-ingress.md) (the ingress listener, its
  cookies under a prefix, its origin rule)
- **Concerns**: the desktop app at
  [`InstaZDLL/WaveFlow`](https://github.com/InstaZDLL/WaveFlow), which signs
  in through the server's own pages and needs no change in either mode; and
  the Android app, which signs in with a password today and needs the
  browser flow for every account that signs in through the provider, in
  either mode (decision 9).

## Problem

A self-hosted server usually sits beside others that already share one
identity provider — Authentik, Keycloak, Pocket ID, Authelia — so that a
person has one account, one password and one second factor for all of them,
and an administrator disables someone in one place. WaveFlow accounts are
local (RFC-002): a username, an Argon2id web password, and a separate
Subsonic password. #1188 asks for sign-in through OpenID Connect, and for
two modes:

- **alongside**: a person may sign in either through the provider or with
  the local password;
- **provider only**: no local password signs anyone in, so the provider's
  policies — its second factor, its group rules, its lockouts — cannot be
  stepped around.

The request names the settings it expects: the issuer, the client id and
secret, the scopes and the redirect address.

## What exists, and what this must keep working

Read from the code, not from the documents:

- **Signing in** is `AuthService::login` (`src/auth/authentication.rs`),
  behind `POST /api/v2/auth/login` (native) and
  `POST /api/v2/web/auth/login` (browser), both through RFC-017's limiter.
  `AuthService::issue_session_for_account` already issues a session for an
  account whose identity was proved some other way — today, a redeemed
  authorization code. That is the call this RFC ends on.
- **The browser session** (`src/api/web_session/`) is a short access token
  held by the page, a rotating refresh token in an `HttpOnly`,
  `SameSite=Strict` cookie scoped to `/api/v2/web/auth`, and a CSRF cookie.
  `validate_web_origin` compares `Origin` with `WAVEFLOW_PUBLIC_URL` when it
  is set, so a sign-in from any other address is refused with
  `origin_rejected` (#469). On the ingress listener, the cookies sit under
  the prefix and the origin is compared with `Host` (RFC-030 decisions 5
  and 6).
- **The desktop** opens `<server>/authorize?client_id&redirect_uri&code_challenge&state&device_name`
  in the system browser (`src-tauri/crates/app/src/remote/auth.rs` in
  WaveFlow). That route of the web client requires a session; without one it
  remembers the address and sends the browser to `/login`, then back. The
  consent calls `POST /api/v2/oauth/authorize`, and the desktop redeems the
  code at `POST /api/v2/oauth/token` with its verifier.
- **Accounts** have a `password_hash NOT NULL` and a role, `admin` or
  `user`. An account that must not sign in on the web already exists:
  Subsonic's `createUser` stores the hash of a random `web-disabled-…`
  value nobody knows (`create_subsonic_user`, `src/services/admin.rs`).
- **The Subsonic façade** accepts only the dedicated Subsonic password or its
  API key, never the web password, and its wire contract is frozen.
- **The outbound client** (`src/remote/outbound/`) follows no redirect and
  reads no proxy from the environment; bodies are read under a ceiling.

## Decision 1 — Authorization Code with PKCE, as a confidential client

The server is an OpenID Connect *relying party* using the **Authorization
Code flow**, with:

- **a client secret**: the server is a confidential client, which is what
  every provider named in #1188 expects of a web application;
- **PKCE with S256** on top of it, which OAuth 2.1 and RFC 9700 recommend for
  confidential clients as well, and which every one of those providers
  accepts;
- **`state`** and **`nonce`**, both 256 random bits drawn per attempt;
- **the `query` response mode**, the default. `form_post` would bring the
  answer back as a cross-site `POST` to a page the server serves by `GET`
  alone, in a body the page cannot read; `query` hands it to the page
  (decision 3).

The implicit and hybrid flows are not offered: they put tokens in the
browser's address bar. Nor is the device flow, which has no use here (see
decision 9).

**One provider.** One issuer is configured. The link table carries the
issuer so that a second provider is not a migration, but configuring several
is not part of this RFC.

## Decision 2 — the settings

All of them in a new `src/config/oidc.rs`, each a field on `Config` with its
variable documented on it, as every setting is. OIDC is off while
`WAVEFLOW_OIDC_ISSUER` is unset, and nothing below happens.

| Variable | Default | Meaning |
|---|---|---|
| `WAVEFLOW_OIDC_ISSUER` | unset | The issuer URL. Discovery reads `<issuer>/.well-known/openid-configuration`, with one trailing `/` of the issuer removed first so that `https://idp.example/tenant/` is not asked for `//.well-known/…` (OpenID Connect Discovery §4). The issuer itself is kept as typed, for the exact comparison of decision 10. |
| `WAVEFLOW_OIDC_CLIENT_ID` | — | Required with the issuer. |
| `WAVEFLOW_OIDC_CLIENT_SECRET` | — | Required with the issuer. Never logged, never in an answer. |
| `WAVEFLOW_OIDC_TOKEN_AUTH_METHOD` | `client_secret_basic` | How the secret is sent to the token endpoint, `client_secret_basic` or `client_secret_post`: the method registered for this client at the provider (decision 10). |
| `WAVEFLOW_OIDC_SCOPES` | `openid profile` | Space- or comma-separated. `openid` is added if missing. Add `groups` for the providers that need it to send groups (decision 6). |
| `WAVEFLOW_OIDC_NAME` | `single sign-on` | The provider's name on the sign-in button: *Sign in with Authentik*. |
| `WAVEFLOW_OIDC_USERNAME_CLAIM` | `preferred_username` | The claim a new account takes its username from (decision 4). |
| `WAVEFLOW_OIDC_GROUPS_CLAIM` | `groups` | The claim that lists the person's groups. |
| `WAVEFLOW_OIDC_ALLOWED_GROUPS` | empty | When set, a person in none of these groups is refused (decision 6). |
| `WAVEFLOW_OIDC_ADMIN_GROUP` | empty | When set, the role of a linked account follows this group (decision 6). |
| `WAVEFLOW_OIDC_AUTO_CREATE` | `true` | Whether an identity linked to no account creates one (decision 4). |
| `WAVEFLOW_OIDC_ONLY` | `false` | The provider-only mode (decision 7). |
| `WAVEFLOW_SUBSONIC_ENABLED` | `true` | Whether the Subsonic façade is served at all (decision 8). Independent of OIDC. |

**The redirect address is not a setting.** It is built from
`WAVEFLOW_PUBLIC_URL`:
`<public URL>/login/oidc`, a page of the web client (decision 3), the one value the operator
registers at the provider. A second setting that had to agree with the
first would be one more way to be wrong. So **OIDC requires
`WAVEFLOW_PUBLIC_URL`**: a provider redirects to a fixed address, and a
server that does not know its own cannot name one.

**The boot refuses** rather than half-enabling:

- an issuer without a client id or a secret, or the reverse;
- an issuer that is not `https`, except on a loopback host;
- an issuer without `WAVEFLOW_PUBLIC_URL`, or with a public URL that is not
  `https`, except on a loopback host. The provider brings the code and the
  `state` back to that address, and the page then sends them with the
  sealed attempt and its binding; in clear text, whoever sees the requests
  can present them before the browser does, and the session `complete`
  issues is theirs;
- `WAVEFLOW_OIDC_ONLY=true` without an issuer;
- an admin or allowed group that is empty after trimming;
- a `WAVEFLOW_OIDC_TOKEN_AUTH_METHOD` other than the two it accepts.

The boot does **not** reach the provider. A server whose provider is down
must still start, serve its Subsonic clients and its sessions, and say why
the sign-in button fails rather than fail to exist.

## Decision 3 — the round trip, step by step

Two routes under `/api/v2/web/auth/oidc/`, both on the main listener, and one
page of the web client between them:

1. **`POST /api/v2/web/auth/oidc/start`** — called by the sign-in page, with
   `Origin` checked by `validate_web_origin` as the password sign-in is. It
   takes `{ purpose, device_name, return_to }`, where `purpose` is
   `sign_in`, `link` (decision 5) or `setup` (decision 7). It answers
   `{ redirect_to, state, flow, binding, expires_at }`:
   - `redirect_to` is the provider's authorization address, with
     `response_type=code`, `client_id`, `redirect_uri`, `scope`, `state`,
     `nonce`, `code_challenge` and `code_challenge_method=S256`;
   - `state` is the same value, which the browser sees in that address
     anyway;
   - `flow` is the **sealed attempt** below;
   - `binding` is 256 random bits, whose SHA-256 is sealed in `flow`.

   The page keeps `flow`, `binding` and `expires_at` in **`sessionStorage`**,
   **under a key named after the `state`** — `waveflow.oidc.<state>` — then
   navigates to `redirect_to`. Each attempt has an entry of its own, and
   no attempt overwrites another.
2. The person signs in at the provider, which sends the browser to the
   redirect address, **`<public URL>/login/oidc`**, with `?code&state` (or
   `?error&state`). That is a route of the web client, not of the API: the
   server serves the client there, as it serves every client route. The
   page reads `code` and `state`, takes the entry **for that `state`** out of
   `sessionStorage` — removing it, and only it, so a reload has nothing to
   present and no other attempt is touched — drops any entry past its
   `expires_at`, and removes the query from the address bar with
   `history.replaceState`. No entry for that `state` means the attempt was
   not started in this tab, or has already been presented, and the page
   says the sign-in failed without calling the server.
3. The page calls **`POST /api/v2/web/auth/oidc/complete`**
   `{ flow, binding, code, state, device_name }`, with `Origin` checked by
   `validate_web_origin`. The server opens `flow`, checks it against
   `binding` and `state`, redeems the code, validates the ID token
   (decision 10), resolves the account (decision 4), and answers as
   `POST /api/v2/web/auth/login` does: through `issue_session_for_account`
   and `web_auth_response`, the access token in the body and the session
   cookies set, plus the `return_to` to navigate to. A failure answers
   `4xx` with one code of a fixed vocabulary (decision 11), which the page
   shows. A provider's `?error` is handed to the same route, which answers
   `oidc_cancelled` or `oidc_failed` and consumes the attempt.

*Amended in the implementation:* the device name is taken by `start` and
sealed in the attempt, so `complete` does not take it again. And
`oidc_unavailable` answers `503`, like every other outage of this server,
rather than a `4xx`: the others are `400` (`oidc_failed`) and `403`.

**The sealed attempt.** `flow` is the AEAD-sealed tuple `(kind, purpose,
state, nonce, PKCE verifier, SHA-256 of binding, device name, return_to,
the session or the invitation for a link, expiry ten minutes on)`, sealed
under the instance key through `SecretBox`, as stream tickets are, with a
kind tag of its own so that no other sealed value can be presented as one.
The browser holds it but cannot read or change it.

Keeping it in the browser rather than on the server is deliberate:

- **Nothing to fill.** `start` is reachable without an account. A table or
  a map of pending attempts is something any stranger can fill, and either
  its bound refuses real people or its absence grows without one. A sealed
  value costs the server nothing until it comes back.
- **The verifier never touches the disk**, and a restart forgets nothing that
  matters: an attempt in flight simply completes.

**Why `sessionStorage`, and not a cookie.** An earlier draft carried the
attempt in a cookie. A cookie is the wrong container for it, for two reasons
that review found:

- **A cookie can be set by another service on the same host.** Cookies are
  isolated by host, not by port, and `__Host-` does not change that. A
  service on `localhost:8000`, or on another port of the server's own
  host, can set a cookie that the server's pages then receive. A cookie
  without `__Host-` can be set by any sibling subdomain too. Such a service
  runs `start` itself, plants the sealed attempt it got in the victim's
  browser, and sends the victim to the callback with its own code and
  `state`: the attempt opens, the `state` matches, and the victim is signed
  into the attacker's account. That is *login CSRF*.
- **One cookie serves one attempt, and a late answer can erase a newer
  one.** A callback that clears the cookie after its token exchange can
  clear the cookie of an attempt started in another tab during that
  exchange, since a browser knows a cookie by its name, host and path
  alone.

`sessionStorage` has neither weakness. It belongs to one origin — scheme,
host **and port** — so no other service, on another port or another host,
can write into it. It belongs to one tab, and within the tab each attempt
has its own entry, keyed by its `state`.

**So no attempt wins over another: each completes on its own, within its
ten minutes.** There is no "last tab wins" left to define:

- two attempts in two tabs are two entries in two storages, and an answer
  in one never reaches the other;
- two attempts in one tab — the person starts one, comes back, starts
  another — are two entries, each found by the `state` the provider brings
  back with it. The first attempt's answer, however late, removes only its
  own entry;
- the server's answer to `complete` sets no cookie of the attempt and
  clears nothing in the browser. It sets the session cookies, as a
  password sign-in does, and a second sign-in completing afterwards
  replaces them in the same way.

An attempt stops being presentable when its entry is taken out by the page
that received its `state`, when its ten minutes pass, or when the server
has reserved its `state` (*Concurrent calls* below), whichever comes first.

**Cookies are still shared between the ports of one host.** Moving the
attempt out of cookies settles it for this flow, but not for the session:
the refresh and CSRF cookies of the web session, like every cookie, are
sent to every port of the host that set them, and can be set from any of
them. That has been true since RFC-002, OIDC or not. The operator guide
therefore says to give WaveFlow **a host name of its own** —
`music.example.org`, not a port beside other services on
`example.org` or `localhost` — whenever another service on that host is not
trusted as much as WaveFlow is.

**Bound to the browser.** The server refuses at `complete` unless `flow`
opens, has not expired, its sealed `state` equals the presented one, and
the SHA-256 of the presented `binding` equals the sealed one, both compared
in constant time. That `Origin` names the public URL is checked too, and a
page of another site cannot make that request without a preflight the server
does not grant. An attacker can still send someone to `/login/oidc` with
their own code and `state`. The victim's tab, though, holds either nothing
or its own attempt, whose `state` and binding are not the attacker's, so the
call fails with `oidc_failed`. The attacker cannot put their attempt into the
victim's `sessionStorage`: only a script running on the server's own origin
can, and a script there already acts as the victim on every route. The
client's Content-Security-Policy (RFC-019) is what keeps such scripts out.

**Nothing reaches the provider before the attempt checks out.** `complete`
verifies `flow`, `binding` and `state` first; only then does it call the
token endpoint. A forged call costs one decryption.

**And what reaches it is bounded per address.** `start` is free, so anyone
can draw attempts and present each with an invented code, and each would
then cost a request to the provider — which may in turn limit this server's
address and refuse the real sign-ins. So a call that has passed those checks
takes a slot in RFC-017's limiter before the token request, under the
request's address bucket (RFC-017 decision 2, RFC-030 decision 1 on the
ingress listener) and a fixed account key of its own, `oidc`: twenty in a
sliding minute, as for passwords. A slot is given back when the round trip
succeeds, and kept when the provider refuses the code, so a person who signs
in many times is never refused and a stream of invented codes is. Past the
limit the call fails with `oidc_failed` without reaching the provider.

**Concurrent calls.** An attempt is usable once, and two calls presenting it
at the same moment — a double click, a replay — must not both reach the
provider. So `complete` runs, in this order:

1. it opens `flow` and checks it against `binding` and `state`;
2. it takes its limiter slot, as above;
3. it **reserves the `state`**, by an atomic insert-if-absent into the set
   of spent states, under that set's lock. If the `state` is already there,
   another call holds it, and this one fails with `oidc_failed` without
   reaching the provider;
4. only then does it make the token request.

**A `state` is consumed when it is reserved, whatever follows**: a provider
that refuses the code, a token that fails validation, an account that cannot
be resolved, or a success. Nothing makes it usable again, so a failed attempt
is retried from `start`. A call refused at step 1 or 2 consumes nothing.
Nothing is cleared in the browser by the server's answer, so an answer
arriving late cannot disturb an attempt started since.

The set of spent states has a bound of its own, separate from the limiter's
windows. It holds at most **65,536** entries, a hash of the `state` and its
expiry each. An entry is pruned only once its attempt has expired, never
before, since an evicted `state` could be presented again. When the set is
full of entries still live, a new call is refused with `oidc_unavailable` at
step 3, and a `warn` line says the set is full. It fails closed for the next
sign-in rather than open for a replay, as RFC-017's table does for a new
key. What fills it is every call that passed steps 1 and 2. A code the
provider refuses keeps its limiter slot, so one address adds at most twenty
such entries a minute, two hundred in the ten minutes an entry lives.
Filling the set with invented codes therefore takes some 330 addresses (or
IPv6 `/64`s) at once, or tens of thousands of successful round trips, each
with a code the provider issued. Either way, the cost falls on whoever signs
in through the provider in those ten minutes, and the set empties as
entries expire.

**`return_to`** is a path inside the client, checked on the server. A value
is refused if it contains any control character — U+0000 to U+001F and
U+007F — anywhere: a browser removes tabs and line breaks from a URL before
resolving it, so `/\t/evil.example` would become `//evil.example`, another
host. The client's `safeInternalPath` (`webapp/src/api/oauth.ts`) has refused
them since #475. Then the value is resolved against the public URL with the
same URL parser the server uses for every address, and kept only if the
result has the public URL's origin. What is sealed, and what `complete`
answers, is that **absolute** URL, never its path alone: `/a/..//evil.example`
resolves on the public origin to the path `//evil.example`, which, extracted
and used as a relative reference, names another host. An absolute URL on the
public origin cannot be read that way. Anything else becomes the public
URL's root. It is what carries a desktop's `/authorize?…` through the
detour (decision 9). It is sealed, so the provider never sees it and the
browser cannot change it on the way back.

**The flow stays on the public address.** `start` and `complete` pass
`validate_web_origin`, which, with `WAVEFLOW_PUBLIC_URL` set — and decision 2
requires it — refuses every other origin, exactly as the password sign-in has
since #469. A page opened at `http://192.168.1.10:4533` therefore says that
signing in through the provider is done from the public address, and links
to it, rather than start an attempt in a `sessionStorage` the provider will
never send the browser back to.

## Decision 4 — which account an identity is

**An identity is the pair (issuer, `sub`), and nothing else.** OpenID Connect
guarantees that `sub` is unique and never reassigned within an issuer; no
other claim carries that promise. A username, a display name or an email
address can be edited by its owner in most providers, reused after an
account is deleted, or shared between two providers. Matching on any of them
would hand an account to whoever next carried the value.

A new table, in a dated migration:

```sql
CREATE TABLE account_oidc_identity (
    issuer TEXT NOT NULL CHECK (length(issuer) > 0),
    subject TEXT NOT NULL CHECK (length(subject) BETWEEN 1 AND 255),
    user_id TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    last_sign_in_at INTEGER,
    PRIMARY KEY (issuer, subject),
    UNIQUE (user_id, issuer)
) STRICT;
```

One identity per account per issuer, one account per identity. Deleting the
account deletes its link. The issuer is stored exactly as discovery
confirmed it (decision 10), so **changing `WAVEFLOW_OIDC_ISSUER` matches no
existing link**: a different issuer is a different set of people, even when
it names the same provider moved to a new address. The operator guide says
so, and how to carry the links across (decision 5's administrative link).

At `complete`, once the token is valid:

1. **A link exists** for (issuer, `sub`): that account. If it is disabled,
   the attempt is refused like a wrong password is.
2. **No link, `WAVEFLOW_OIDC_AUTO_CREATE` is true** (the default), **and
   the instance has been set up**: a new account is created and linked in
   one transaction under the writer gate. *Set up* means that at least one
   account exists, which is what RFC-019's setup gate already asks, and it
   is checked again inside that transaction, so a concurrent setup cannot
   slip between the check and the insert. While no account exists, an
   ordinary sign-in creates nothing and is refused like case 3: the first
   account is the setup's, made with the setup token (RFC-019, and decision 7
   for doing it through the provider). Otherwise anyone the provider lets in
   could create the first account on a fresh instance without the token, and
   the setup would then refuse its rightful operator with `409`. The new
   account:
   - its **username** is the `WAVEFLOW_OIDC_USERNAME_CLAIM` claim, trimmed
     and checked by the rule every username follows (`validate_name`). A
     claim that is missing, invalid or **already a WaveFlow account's name**
     refuses the attempt. It never takes the existing account over, and it
     never invents a variant — `alice-2` is not anyone's name, and would be
     what Subsonic clients have to be configured with;
   - its **role** is `user`, or `admin` when decision 6's group says so;
   - its **password** is the hash of a random value nobody knows, as
     Subsonic's `createUser` already does: the account cannot sign in with a
     password until an administrator gives it one;
   - it is a member of **no library**, as an account created on the
     administration page is, until an administrator grants some. The client
     already has a page for an account that reaches no library, and says to
     ask an administrator;
   - the creation is recorded in `audit_event` as `oidc.account_created`.
3. **No link, and auto-creation is off**: refused. Only an account an
   administrator or its owner has linked beforehand (decision 5) signs in.

**The username is fixed at creation.** A later change of
`preferred_username` at the provider renames nothing: WaveFlow's username is
what Subsonic clients sign in with, and an identity's claims are not trusted
to rename an account — only to say who is signing in.

**An existing account with the same name is never linked by its name.** Its
owner links it themselves, or an administrator does (decision 5). The
refusal does not say why (decision 11): *no account is linked to this
identity, and none could be created*. Telling the person that the name is
taken would confirm that an account of that name exists, which RFC-002's rule
says is never confirmed to someone not entitled to it.

**Email is not used.** Not to match, not to create, and `email_verified`
does not change that: a verified address proves the person received a
message, not that they are the account that once registered it.

## Decision 5 — linking an existing account, and unlinking

Three ways, and none matches a name:

- **By its owner**, while signed in: *Settings › Account › Link to
  <provider>* calls `POST /api/v2/web/auth/oidc/start` with
  `purpose=link`, authenticated by the session's bearer token besides the
  origin check. That must be an **interactive** session, one whose origin
  (decision 7) is `password` or `oidc` — a person signed in, on the web or
  in a native app. An API token is refused, and so is a **delegated**
  session, one that an API token authorized: it keeps every right its token
  gave it, but proves no person, and binding an identity is a claim about a
  person. A **`legacy`** session, one made before the upgrade, is refused
  too, since it may be either. All answer
  `403 interactive_session_required`, and the client says to sign in again.
  **The sealed attempt carries the session's id**,
  not only the account's. At `complete`, the link is made only if that
  session is still live: not revoked, its refresh not expired, and still the
  account's. Signing out, a password reset that revokes the account's
  sessions, or an administrator revoking the device between `start` and the
  provider's return cancels the link with `oidc_failed`, and nothing is
  written. The person has proved both sides — a WaveFlow session that is
  still theirs and the provider — in one gesture. It is refused if that
  identity is already linked to another account, or if this account already
  has a link to this issuer.
- **By an invitation an administrator issues**, the way that needs no
  identifier from the provider:
  `POST /api/v2/admin/users/{username}/oidc/invitation`, the administration
  page, or `waveflow-server account oidc-invite <username>`, answers a
  one-time address, shown once, valid 24 hours. Whoever opens it signs in at
  the provider (`purpose=link`, with the invitation sealed in the
  attempt), and the identity that comes back is linked to that account. Only
  the invitation's SHA-256 hash is stored, in a table of its own beside the
  link table, and it is spent by its first redemption, successful or not, as
  an authorization code is. Issuing a new one for the account revokes the
  previous one. This is the way for an account whose owner cannot sign in
  with a password — in the provider-only mode, for instance — and for
  carrying the links to a new issuer.
- **By an administrator who types the `sub`**:
  `PUT /api/v2/admin/users/{username}/oidc { subject }`, the administration
  page, and `waveflow-server account link-oidc <username> --subject <sub>`.
  The value must be the `sub` **this client receives**, which is not always
  the identifier the provider's own pages show. A provider may issue
  *pairwise* subjects, a different `sub` for each client (OpenID Connect
  Core §8), and some derive the `sub` from the user by a setting of the
  client, such as Authentik's *subject mode*. Authelia does not show the
  `sub` at all. *Amended after trying it:* Authentik's default mode,
  *Based on the User's hashed ID*, gives the user's `uid` as the `sub`,
  measured against Authentik 2025.8, so this draft's claim that it differs
  from the identifier Authentik shows was wrong. Its other modes (the user's
  id, UUID, username or email) do change it.
  The guide says, for each of the four providers, where the right value can
  be read, or which setting makes the displayed identifier the `sub`. Where
  that is not possible, the invitation is the way. Once an identity is
  linked, the administration page shows its `sub`, so a value that was
  typed can at least be compared with the one that arrives.

**Unlinking by the owner asks for their local password.**
`DELETE /api/v2/account/oidc { password }` is refused unless `password` is
the account's web password. It is checked by `AuthService` as a sign-in
is, through RFC-017's limiter on the web surface, so it is no new oracle.
Unlinking is the one gesture that could leave an owner with no way in. An
account the provider created has a password nobody knows (decision 4), so
once unlinked its next sign-in through the provider would fail too: no
link, and its username is taken, by itself. Asking for the password makes
that case impossible rather than merely warned of: an owner who cannot type
a password has no other way in, and cannot remove the one they have. There
is no route today for an owner to set their own web password, so such an
owner asks an administrator to give them one first. In the provider-only
mode, the owner's unlink is refused outright with
`403 password_sign_in_disabled`, since no password signs in there anyway.
Unlinking by the owner also takes an interactive session, as linking does.

**Unlinking by an administrator** —
`DELETE /api/v2/admin/users/{username}/oidc` and
`waveflow-server account unlink-oidc <username>` — needs no password, and
can therefore leave an account with no way in. The server cannot tell a
password someone knows from one nobody does, so for every account the
provider created (`audit_event` `oidc.account_created`), the administration
page says so before unlinking, and offers an invitation (above) or a new
password in the same dialog. In the provider-only mode it offers **the
invitation alone**, since no web password is set there (decision 7), and it
says so for every account, since no password signs in there anyway.

Each is an `audit_event`: `oidc.linked`, `oidc.unlinked`. An unknown
username on the administrative routes is `404`, like every other account
route.

*Amended in the implementation:*

- **When an invitation is spent.** It is spent once the provider has
  answered for an identity, whatever the link then does — a link refused
  because that identity is another account's spends it too, and so does an
  identity in none of the `allowed_groups`, which is spent before it is
  refused, so that no one else can try the same address. A sign-in
  declined at the provider, or a provider that could not be reached, brought
  no identity back and leaves it usable, so the person tries the same address
  again rather than asking for a new one. `start` checks that the invitation
  is live before it sends anyone to the provider, and spends nothing. Its
  address is `<public URL>/login/oidc/invitation#<secret>`: the secret is in
  the fragment, which no request, log or `Referer` carries. Issuing one is an
  `audit_event` too, `oidc.invitation_issued`.
- **What `complete` answers for a link.** An owner's link answers
  `{ linked, return_to }` and no session: the one the owner has stays. An
  invitation's link then signs that identity in to the account, as a sign-in
  through the provider does, disabled account and admin group included.
- **A wrong password at the owner's unlink** answers
  `403 password_incorrect`, not `401`: the session is fine, and a `401` would
  send the client to refresh it.
- **The commands** take the account as `--username`, and the administrator
  acting as `--actor`, as every other account command does:
  `account oidc-invite`, `account link-oidc --subject`, `account unlink-oidc`.

## Decision 6 — groups: who may enter, and who is an administrator

Groups are read from `WAVEFLOW_OIDC_GROUPS_CLAIM`, an array of strings or a
single string, in the ID token or in the userinfo answer (decision 10).
They are compared exactly, case included: providers name groups as their
administrators typed them, and two groups differing only by case are two
groups.

- **`WAVEFLOW_OIDC_ALLOWED_GROUPS`**, when set, is checked at **every**
  sign-in through the provider, not only at creation: someone taken out of
  the group is refused at their next sign-in. Unset, whoever the provider
  lets through may enter — which is how most of these providers are meant to
  be used, with an access policy on the application itself.
- **`WAVEFLOW_OIDC_ADMIN_GROUP`**, when set, makes the provider the source of
  a linked account's role: at each sign-in through it, the account becomes
  `admin` when the group is listed, `user` when it is not. Two rules keep
  that from going wrong:
  - **the last enabled administrator is never demoted by it.** The sign-in
    goes on with the role unchanged and a `warn` line says that the group no
    longer lists the instance's only administrator. A misconfigured group
    must not leave a server nobody can administer;
  - **the role of a linked account is not changed by hand** while the
    setting is set: the administration page shows it as managed by the
    provider, and the API refuses the change with `409
    role_managed_by_provider`. A change the next sign-in would undo silently
    is worse than one that is refused.

  A promotion or a demotion is an `audit_event`, `oidc.role_changed`.
  Unset, the role is WaveFlow's to manage, as today, and the provider's
  groups never touch it.

**Missing groups are an empty list.** A provider that sends no groups claim —
because `groups` is not among the scopes, or a mapper is missing — makes
everyone a non-member: refused if an allowed group is set, `user` if an
admin group is. The guide gives, for each of the four providers, what makes
it send groups.

**Groups act on sign-in through the provider, and on nothing else.**
Removing someone from the allowed groups refuses their next sign-in through
the provider, and that is all it does. WaveFlow keeps no token of the
provider's (decision 10), so it does not learn of the change until that
attempt, and **the refused attempt revokes nothing**. Their open sessions,
web and native, their API tokens and their Subsonic password stay governed
by their own expiry and by revocation in WaveFlow, before that attempt and
after it. To end them, an administrator disables the account in WaveFlow —
see *What this RFC does not do*. The same holds for a demotion by the admin
group: it changes the role, which every request reads from the account, and
revokes no credential.

## Decision 7 — two modes, and how to recover from the second

**Alongside** (`WAVEFLOW_OIDC_ONLY=false`, the default once an issuer is
set): the sign-in page offers the provider's button above the password form,
and both work for every account that has what they need.

**Provider only** (`WAVEFLOW_OIDC_ONLY=true`):

- **no password signs anyone in**: `POST /api/v2/auth/login` and
  `POST /api/v2/web/auth/login` answer `403 password_sign_in_disabled`
  before the limiter, before any lookup and before any hashing — there is
  nothing to guess, so nothing to count. Administrators are not exempted:
  an exemption is the bypass the mode exists to close, and the account most
  worth stealing is the one that would have it;
- **no web password is set or changed**: the account settings do not offer
  it, the administration API refuses `web_password` with the same code, and
  creating an account through the API takes an optional `oidc_subject`
  instead of a password;
- **the sign-in page shows the provider's button alone**;
- **Subsonic's `createUser`, `updateUser` with `password` and
  `changePassword`** answer error 50, *not authorized*: the first would
  create an account the provider has never seen, and the other two set a
  Subsonic password from a request that no provider sign-in stands behind.
  The table below lists them with the other operations that open a way in;
- **the password setup is closed**: `POST /api/v2/setup` answers
  `403 password_sign_in_disabled` after the origin check and before the
  token, **even with the right token**. It would create an administrator
  who signs in with a password, which is the account this mode forbids;
- **the first administrator is created through the provider**: the setup
  page, given the setup token (RFC-019), calls `start` with `purpose=setup`
  and the token. The token is checked there, in constant time, as it is
  today. At `complete`, the gate must still be open, and the account and
  its link are created **in one transaction under the writer gate**: the
  account by the statement `bootstrap_admin` already uses, an insert
  `WHERE NOT EXISTS (SELECT 1 FROM account)`, then the link, then the
  `instance.bootstrapped` audit event. An insert that adds no row means
  another setup won, and the transaction writes nothing — no account, no
  link — and fails with `oidc_setup_closed`. Then the gate closes, and the
  first library is made from `WAVEFLOW_MUSIC_DIR`, as the password setup
  does. Two setup completions at once — two browsers, each with its own
  token-checked attempt — therefore make exactly one administrator and one
  link. That is the test the implementation must have. The same setup
  through the provider is offered alongside too, where it races the
  password setup through the same statement;
- **a new way in is opened only from a session the provider opened** — see
  *The origin of a session* and *What opens a new way in*, below.

**The origin of a session.** Each session records how it began, in an
`origin` column on the `session` row, with one of four values:

- `password` — a person signed in with a password, on the web or in a
  native app;
- `oidc` — a person signed in through the provider;
- `delegated` — no person signed in: an API token authorized the session,
  through the native consent. That route accepts an API token with `write`
  today (`src/api/oauth.rs`), in both modes, and keeps doing so alongside;
- `legacy` — the session or the grant was made before this column existed,
  and nobody knows how. That is not a guess left open: the server already
  lets an API token authorize a native session, and the database keeps no
  trace of which sessions began that way. So a row the migration finds
  cannot be called `password` without calling some delegated sessions
  interactive.

A session is **interactive** when its origin is `password` or `oidc`, and
only then: `delegated` and `legacy` are not.
`oauth_authorization` gets the same column, so the origin travels:

- a grant records the origin of whatever consented — the session's, or
  `delegated` for an API token;
- the session a grant is redeemed for inherits it;
- a refreshed session keeps it;
- a consent given by a delegated session is delegated in turn, and one
  given by a `legacy` session is `legacy`.

An origin is therefore never upgraded on the way. A delegated or `legacy`
session keeps every right it had, scopes and all (RFC-002), and is refused
only what needs a person: binding an identity (decision 5), and, in this
mode, opening a new way in. A `legacy` session stays `legacy` through
every refresh; **the person's next sign-in** — with a password or through
the provider — makes a new session whose origin is known, and only that
one is interactive.

**What opens a new way in.** In this mode, each operation below refuses any
caller but a session whose origin is `oidc` — never a session born of a
password, never a delegated one, never an API token whatever its scopes —
with `403 provider_sign_in_required` on the native API and Subsonic's error
50 on the façade:

| Surface | Operation |
|---|---|
| native | the device consent, `POST /api/v2/oauth/authorize` |
| native | issuing an API token to another account, `POST /api/v2/admin/users/{username}/tokens` |
| native | issuing an API token to oneself, `POST /api/v2/api-tokens`, which accepts any caller with `write` today (`src/api/tokens.rs`) — an API token included, so a token kept from before the switch could otherwise mint another |
| native | setting or rotating a Subsonic password or key, `PUT /api/v2/subsonic-credential` and `PUT /api/v2/admin/users/{username}/subsonic-credential` |
| native | `subsonic_password` on `PATCH /api/v2/admin/users/{username}` (`web_password` there is refused outright, above) |
| native | creating an account, `POST /api/v2/admin/users`, which in this mode takes an `oidc_subject` instead of a password |
| native | issuing a link invitation, and assigning a `sub` by hand (decision 5) |
| Subsonic | `createUser`, `updateUser` with `password`, `changePassword` |

The Subsonic methods are refused whoever calls them, since a Subsonic
request is authenticated by a Subsonic credential and never carries a
session at all. That changes the frozen contract only under a mode an
operator chose, and the compatibility document lists all three methods.

**What is not a new way in stays as it is.** Revoking anything — a session,
a device, an API token, a Subsonic credential, a link — and administering
accounts that exist — their role, their libraries, disabling or enabling
them, deleting them — create no credential. They stay governed by the
caller's role and scopes, as today, from any credential. The line is drawn
there on purpose: this mode decides how a person gets in, and an
administrator's token that can already demote, disable or delete accounts
gains nothing from it that it did not have.

**Switching the mode on** ends what was not born of the provider. At each
boot with `WAVEFLOW_OIDC_ONLY=true`, before the listener opens, in one
transaction:

- every session whose `origin` is not `oidc` is revoked — web and native,
  delegated ones included, and the native sessions the desktop received
  from a consent given by a password session;
- every authorization code not yet redeemed whose `origin` is not `oidc` is
  marked spent, so a consent given a minute before the switch cannot be
  cashed in after it;
- one `audit_event`, `oidc.only_enforced`, records how many of each.

The migration that adds `origin` gives every existing row, in `session` and
in `oauth_authorization`, the value `legacy`:

- **alongside**, a session open before the upgrade keeps working as it
  did, with its rights and its expiry, through every refresh, and is
  refused only an identity link until the person signs in again. A code
  issued before the upgrade and redeemed after it gives a `legacy`
  session, the same way;
- **in the provider-only mode**, `legacy` is not `oidc`, so the first boot
  revokes every session and spends every code that predates the upgrade.
  Later boots find nothing to revoke.

Switching the mode off restores nothing.

**API tokens survive the switch, as they are.** *Decided with the
maintainer on 2026-11-29.* A script keeps using the rights it was already
given, with the same scopes and the same expiry. Revoking the tokens would
stop the scripts without asking their owners, and a token is a credential
already issued, not a sign-in. What a token cannot do in this mode is open
a new way in, by the table above: it cannot authorize a device, issue
another token, set a Subsonic password, create an account or bind an
identity. That matters most for an administrator's token kept from before
the switch. The administration page lists the tokens with their creation
date, so the operator can see what predates the switch, and the guide says
to review them before switching. The Subsonic passwords survive too, under
decision 8.

What stays in this mode, and why:

- **API tokens**, as they are, under the rules just above.
- **The dedicated Subsonic password**, unless decision 8 turns the façade
  off.
- **The command line.** Whoever runs `waveflow-server account …` on the
  server already holds the database and the instance key; nothing the HTTP
  surfaces refuse protects anything from them.

**Recovery is the command line, never a password left open.** When the
provider is gone — down, misconfigured, its issuer changed — the operator
sets `WAVEFLOW_OIDC_ONLY=false`, restarts, creates an administrator with
`waveflow-server account create-admin` if no account has a known password,
and signs in. Or links an account to the right identity with
`account oidc-invite` or `account link-oidc`. The operator guide says this in the section that
introduces the mode, not at the end of it.

**Moving an instance into the mode** is done alongside first: every person
links their account from their settings, the administration page shows who
has not, and only then does the operator set the variable. The page lists
the accounts without a link so that the switch locks out nobody by surprise.

*Amended in the implementation:*

- **`WAVEFLOW_OIDC_ONLY=true` without an issuer refuses to boot.** Read
  otherwise it would be no password and no provider either: nobody could sign
  in.
- **The setup through the provider** is `start` with `purpose: "setup"` and
  `setup_token`. A wrong token answers `403 setup_token_rejected` and sends
  nobody to the provider; an instance already set up answers
  `409 oidc_setup_closed`, at `start` and at `complete`. The account it makes
  gets both `instance.bootstrapped` and `oidc.account_created`, the second
  because, like an account the provider created at sign-in, it has no password
  its owner knows. A username claim missing or invalid answers
  `oidc_account_unavailable` and leaves setup open. `complete` answers the
  session a sign-in does: the new administrator is signed in.
- **Creating an account through the API**: `web_password` is optional and
  `oidc_subject` is new. In this mode `web_password` is refused
  (`password_sign_in_disabled`) and the account is made with a password nobody
  knows, linked to `oidc_subject` when one is given, in the same transaction,
  so a `sub` another account holds creates no account either (`409`). Such an
  account gets `oidc.account_created` too, as the setup's does: it is what
  every view reads as "no password its owner knows".
  Alongside, an account may be made the same way with an `oidc_subject` and no
  password; with both, or neither, it is `422`.
- **`subsonic_password` on `PATCH /api/v2/admin/users/{username}`** changes a
  Subsonic password that exists, as before; it creates none.
- **`oidc.only_enforced`** is written at every boot in this mode, with
  `sessions_revoked` and `codes_spent` in `details_json`, zero included, so the
  log of boots in the mode is complete.
- **Inside Home Assistant's ingress, nobody signs in in this mode**: the
  password is refused and the provider's redirect cannot come back there
  (decision 12). The page says to open the server's own address.

## Decision 8 — Subsonic stays, and can be turned off

**OpenID Connect cannot serve the Subsonic API.** Its clients — Symfonium,
DSub, Feishin, Tempo — send a username with a password, a salted token or an
API key on every request; none of them can open a browser, follow a
provider's sign-in and hold its tokens. So **the dedicated Subsonic password
stays**, in both modes, as RFC-002 defines it: a password per application,
never the web password, set by the signed-in account from its settings.

It is a local secret, and in the provider-only mode it is the one that
remains. That is stated, not hidden:

- **it is not a way around the provider's sign-in.** It opens the Subsonic
  API alone, never a web session or a native one, and in this mode it is
  set only from a session the provider opened (decision 7);
- **for an operator who wants no local secret at all**,
  `WAVEFLOW_SUBSONIC_ENABLED=false` stops serving the façade: `/rest/*` is
  not mounted and answers the JSON `404` every unknown API path answers; the
  settings do not offer the Subsonic password, and its routes refuse with
  `409 subsonic_disabled`. The variable is independent of OIDC, since an
  instance used only from the web and the desktop has no use for the façade
  either way.

## Decision 9 — the desktop and the Android app

**The desktop needs no change.** It already signs in through the server's
own pages: it opens `/authorize` in the system browser, which sends a
browser with no session to `/login`. With OIDC configured, that page offers
the provider; its `start` call carries the `/authorize?…` address as
`return_to`; `complete` issues the web session and the page returns there; the
consent and the code exchange proceed exactly as today. The desktop never
talks to the provider, never holds its tokens, and keeps the session the
server issues it, rotated as today. Both modes work, since the desktop never
sends a password itself.

**The Android app** signs in with `POST /api/v2/auth/login` today (the phone
link in WaveFlow's RFC-008): a username and a password, typed into the app.
**Anyone who signs in through the provider needs another way, in either
mode.** An account the provider created has no password anyone knows
(decision 4), so it cannot sign in on Android at all, alongside included;
and in the provider-only mode the route refuses every password. Only an
account that also has a known password keeps signing in as today, and only
alongside. The way for everyone else is the desktop's: `/authorize` in a
Custom Tab, a redirect to a reverse-domain scheme, which
`validate_redirect_uri` already accepts, and PKCE. Until the Android app
does that, the operator guide says plainly that it cannot sign in an account
the provider created. That change is the Android repository's; the server
needs nothing more.

**No provider token reaches a native client**, and the server's native
tokens keep their meaning: whoever holds one holds a WaveFlow session, not a
provider's.

## Decision 10 — what is checked, and what is kept

**Discovery.** Fetched on first use, then cached for an hour, through the
outbound client: no redirect followed, no proxy from the environment, the
body read under a ceiling (RFC-023). The `issuer` in the document must equal
the configured one exactly (OpenID Connect Discovery §4.3), or nothing is
used. A provider that does not list `S256` among
`code_challenge_methods_supported` is still asked with it — most omit the
field — and one that rejects it fails the sign-in with a code that says so.

**Every address the document names is `https`.** The four the server uses —
`authorization_endpoint`, `token_endpoint`, `userinfo_endpoint` and
`jwks_uri` — must each be an absolute `https` URL, or the document is not
used. The sign-in fails with `oidc_unavailable`, and a `warn` line names
the field. The issuer's own scheme, which decision 2 checks, says nothing
about them: a document fetched over TLS may still send the browser, the
code or the secret somewhere in clear text. **The one exception is the
loopback, and it is exact**: an `http` address is accepted only when the
configured issuer is itself an `http` URL on a loopback host, and the
address's host is a loopback host too. A loopback host is `localhost`, an
address in `127.0.0.0/8`, or `::1`, written as such, and no name that
resolves to one. That is a provider run on the same machine, for a trial or
a test, and nothing else: an `https` issuer whose document names an `http`
endpoint, even a loopback one, is refused.

**The token request.** The code, the verifier and the redirect address are
sent to the token endpoint with the client secret, by the method
**`WAVEFLOW_OIDC_TOKEN_AUTH_METHOD`** names: `client_secret_basic` (the
default, and the specification's) or `client_secret_post`. The method is
not guessed from `token_endpoint_auth_methods_supported`. That list
describes what the provider can do, not how this client was registered
with it. Authelia, for one, lists both and requires the one its client
entry names, so a choice drawn from the list can be one the provider then
refuses. When the document lists methods and the chosen one is not among
them, a `warn` line says so at the first discovery, and the attempt is made
anyway: the provider is the one to refuse it. The operator guide gives, for
each of the four providers, which method its client entry uses by default
and which setting changes it on either side. A request that fails
or times out fails the sign-in; nothing is retried, since a code is spent at
the provider on its first presentation, as it is here.

**The ID token**, from the token answer, on a TLS connection the server
opened itself:

- **its signature**, against the provider's `jwks_uri`, cached and fetched
  again at most once a minute when a `kid` is unknown, so that a provider's
  key rotation is followed and a stream of forged `kid`s is not a stream of
  requests;
- **its algorithm** is asymmetric — RS256, PS256, ES256 or EdDSA, the ones
  the document lists and the key's type allows. `none` and the HMAC family
  are refused: a symmetric token is keyed with the client secret, which
  every one of these providers can avoid with a signing key, and accepting
  both kinds is how algorithm confusion happens;
- **`iss`** equals the configured issuer; **`aud`** is the client id, as a
  string or as an array holding it alone. OpenID Connect Core §3.1.3.7
  requires refusing a token that names audiences the client does not trust,
  and this server trusts no other: a token issued for several clients at
  once is refused even when its **`azp`** names this one. When `azp` is
  present, it is the client id;
- **`exp`** is in the future and **`iat`** is not, with 60 seconds of
  leeway either way for clocks that disagree;
- **`nonce`** equals the one sealed in the attempt, in constant time;
- **`sub`** is present, non-empty, at most 255 bytes.

**Userinfo.** When the document names a `userinfo_endpoint`, it is called
with the access token, and its claims complete the ID token's, never replace
them. Its `sub` must equal the ID token's (OpenID Connect Core §5.3.2), or
the sign-in fails. Some providers — Authelia's recent versions among them —
put the username and the groups only there.

**Nothing of the provider's is kept.** Not the ID token, not the access
token, not a refresh token: once the account is resolved, they are dropped.
Decision 13 makes one exception an operator turns on: the ID token of a web
session, sealed, kept only to name that session when signing out of the
provider.
The link table holds the issuer and the `sub`, and the session is WaveFlow's
own, issued and rotated as every other is. Holding a provider's refresh
token would have let the server ask the provider, later, whether a person is
still allowed — at the price of a long-lived secret of someone else's in the
database, and of a server that stops working when the provider does. That
trade is left open, below.

**Implementation.** The `openidconnect` crate is the expected choice, given
the outbound client as its HTTP client so that its requests follow the rules
above. Whichever is used, each check in this decision has its test, against
a provider the integration suite runs in-process with a key it generates.

## Decision 11 — refusals, logs and the existing rules

**What the browser is told** is one code in `/login?oidc_error=`, from a
fixed list, and nothing the provider wrote:

| Code | When |
|---|---|
| `oidc_unavailable` | Discovery, the token request, the keys or userinfo failed, or timed out. |
| `oidc_cancelled` | The provider answered `access_denied` — the person declined, or a policy refused them. |
| `oidc_failed` | The sealed attempt, its binding, the `state`, the ID token or userinfo did not check out, or the provider answered another error. |
| `oidc_not_allowed` | `WAVEFLOW_OIDC_ALLOWED_GROUPS` lists none of the person's groups. |
| `oidc_account_unavailable` | No account is linked and none could be created: auto-creation is off, the username claim is missing or invalid, a username is taken, or the linked account is disabled. One code for all of them, so that it never confirms that a given account exists. |
| `oidc_link_conflict` | A link was asked for, and the identity or the account is already linked. |
| `oidc_setup_closed` | A setup through the provider found an account already there; nothing was created (decision 7). |

The provider's `error_description` is never shown: it is text from another
host, displayed on this server's page.

**What is logged.** Never a code, a `state`, a `nonce`, a verifier, a token,
the client secret or a claim's value — the `sub`, the username and the groups
included. The `/login/oidc` page's path is traced like every other, without
its query string, as `CLAUDE.md` requires, and the page strips the query
from its own address once read. A failure before the provider is reached —
an attempt that does not open, a binding or a `state` that differs — is `debug`, since a
stranger can produce as many as they like. A failure after it — a provider
that answered something wrong, or not at all — is a `warn` line naming the
reason from the table and nothing more, which an operator needs and which
takes a real round trip to cause. Creations, links and role changes are in
`audit_event` with the account's id.

**RFC-017's limiter counts the round trips, not guesses.** Nothing here
checks a password, so the dummy hash and the verification gate do not
apply; the limiter's windows bound how many completions reach the provider
from one address (decision 3). The provider limits its own sign-in.

**The 404 rule holds.** The administrative routes answer `404` for an
unknown username like every other account route; the sign-in's refusals
fold every reason that would name an account into `oidc_account_unavailable`.

**The origin rule holds.** `start` and `complete` both go through
`validate_web_origin`, and `complete` is protected besides by the sealed
attempt, its binding and `state`. The session it issues is the same web session,
with the same cookies, scoped to the root of the main listener.

## Decision 12 — Home Assistant's ingress

**The provider's button is not offered in the panel.** Its redirect returns
to `WAVEFLOW_PUBLIC_URL`, an address outside the panel, whose cookies and storage the
panel never has — the same reason the panel cannot link Last.fm (RFC-030
decision 8). On the ingress listener, `start` answers
`409 oidc_unavailable_here`, and the sign-in page there says that signing in
through the provider is done from the server's own address. Registering the
ingress address at the provider instead is not possible: it carries a token
that changes with each installation of Home Assistant.

So **in the provider-only mode the panel cannot sign anyone in**, since it has
neither the password nor the provider. The panel says so. Signing a Home
Assistant user in from the `X-Remote-User-*` headers, which RFC-030
decision 7 left to a design of its own, would be the way to give the panel a
sign-in in that mode; it is not this RFC's.

## Decision 13 — signing out of the provider too

Signing out of WaveFlow ends WaveFlow's session and nothing else. The
provider's own session stays, so whoever opens WaveFlow next in that browser
and chooses *Sign in with …* is signed straight back into the previous
account, without typing anything; `WAVEFLOW_OIDC_AUTOSTART` removes even the
click. On a machine people share, that is someone else's account. Only
ending the provider's session closes it, for the button and for the
automatic start alike.

**`WAVEFLOW_OIDC_END_SESSION`, off by default.** When it is `true`, *Sign
out* in a web session whose origin is `oidc` sends the browser on to the
provider's sign-out (OpenID Connect RP-Initiated Logout 1.0). It is off by
default because a provider's session is shared: ending it signs the person
out of every application that relies on it, which an operator chooses, not a
release.

**The round trip.** `POST /api/v2/web/auth/logout` revokes the session as
before and, for such a session, answers `200` with `end_session_url` instead
of `204`: the provider's `end_session_endpoint` with `client_id`,
`post_logout_redirect_uri` and, when one was kept, `id_token_hint`. The web
client opens it. The provider ends its session and sends the browser to
`post_logout_redirect_uri`, `<WAVEFLOW_PUBLIC_URL>/login`, built like the
redirect address and registered beside it. No `state` is sent: nothing comes
back that the server has to check, since the session here is already over.

**The ID token, kept sealed.** Without `id_token_hint`, Keycloak asks the
person to confirm the sign-out, and the specification lets a provider refuse
one it cannot tie to a session. So the server keeps, for each web session the
provider opened while the setting is on, the ID token that opened it,
encrypted under the instance key as the Subsonic password is, in
`session_id_token`. A hash would not do: the provider needs the token itself.
It goes with its session in every way a session ends: handed over once by the
sign-out that revokes it, deleted by a trigger when the session is revoked any
other way (an administrator, the provider-only boot, a disabled account), by
cascade when it is deleted, by a sweep at boot and every hour when it merely
expired, and all
of them when the instance key changes, since none is worth moving.

**What goes no further.** A discovery document without
`end_session_endpoint`, or a provider that cannot be reached at that moment,
leaves the provider's session as it is: the sign-out here has happened, the
answer is `204`, and a `warn` line says why. A token that does not open is
dropped, and the sign-out goes to the provider without a hint. The
`end_session_endpoint` is held to decision 10's rule for every address the
document names.

**Who it applies to.** The web player only. A session signed in with a
password, or a `delegated` or `legacy` one, signs out as before. The desktop
and Android apps sign out through their own route and keep their local
sign-out for now; Home Assistant's panel never has a session the provider
opened (decision 12). Back-channel logout, the provider telling WaveFlow that
a session ended there, is the other direction, and stays open below.

## What the web client shows

- **Sign-in**: *Sign in with <name>* above the password form alongside, or
  alone in the provider-only mode; the message for each refusal code. The
  page learns which to show from `GET /api/v2/web/auth/methods`
  (`{ password: bool, oidc: { name, available_here } | null }`, the second false on Home Assistant's ingress), unauthenticated, which says
  nothing a visitor of the page would not see on it.
- **Settings › Account**: whether the account is linked, *Link* and *Unlink*.
- **Administration › Users**: who is linked and under which `sub`, the
  invitation to link (its address shown once), the field for a `sub`, the role
  shown as managed by the provider under decision 6, and the list of
  accounts without a link before a switch to the provider-only mode.
- **Setup**: the provider's button beside the token in the provider-only
  mode.

Every string in the nine locales, as the client's rule requires.

## What does not change

- The password sign-in, the session, its rotation and its cookies, in the
  alongside mode and without OIDC.
- The Subsonic wire contract, except `createUser`, `updateUser` with
  `password` and `changePassword` in the provider-only mode (decision 7) and the whole façade when an operator
  turns it off (decision 8).
- The native Authorization Code + PKCE flow and its routes, except that in
  the provider-only mode the consent requires a session the provider
  opened, and a grant carries that origin to the session it is redeemed
  for (decision 7).
- The ingress listener's rules (RFC-030).

## What this RFC does not do

- **It does not end a session when the provider disables someone.** No token
  of the provider's is kept (decision 10), so the server hears nothing until
  the person tries to sign in through it again, and that refused attempt
  revokes nothing either (decision 6). An administrator disables the account in
  WaveFlow too, which ends its sessions, its API tokens and its Subsonic
  password at once.
- **It does not sign out of the provider by default.** Signing out of
  WaveFlow ends WaveFlow's session; the provider's own session stays, so the
  next *Sign in with …* goes straight through, unless an operator turns
  decision 13 on.
- **It does not configure several providers.**
- **It does not sign anyone in from Home Assistant** (decision 12).

## The order of the work

1. **This RFC.**
2. **The server**, in one pull request: the settings and their boot checks,
   the migration, the round trip and its sealed attempt, the validation, the
   account resolution and the links, the groups, the provider-only mode and
   its refusals, `WAVEFLOW_SUBSONIC_ENABLED`, the commands, the routes in
   the OpenAPI document. Its tests run against an in-process provider
   serving discovery, keys, a token endpoint and userinfo, and include, at
   least: `complete` without an attempt, with another attempt's, with a
   binding that differs, with a `state` that differs, with an attempt
   already spent; the attacker's code and `state` presented beside the
   victim's own attempt, which fails; no cookie set by `start` at all; the
   twenty-first invented code from one address in a minute, which must not
   reach the provider; a full set of spent states, which refuses a new call
   and evicts nothing still live; an ordinary sign-in on an instance with no
   account, which creates none; an invitation presented twice, and one
   revoked by a newer one; two calls presenting the same attempt at once,
   of which exactly one reaches the provider; a call refused by the
   provider, whose `state` stays spent; two attempts in two tabs, each
   completing whatever the order of their answers; two attempts in one tab,
   the first still at the provider when the second starts, whose late
   answer completes and leaves the second's entry in place, and the
   second then completing too; a link whose session was
   revoked between `start` and `complete`, which links nothing; an owner's unlink
   without the right password, and one on an account the provider created;
   a discovery document naming an `http` token, userinfo, authorization or
   keys endpoint beside an `https` issuer, which is refused, and the
   loopback case, which is not; `WAVEFLOW_OIDC_TOKEN_AUTH_METHOD` sending
   the secret the way it names, whatever the document lists; in the
   mixed mode, a session that an API token with `write` authorized: it is
   `delegated`, keeps its token's rights, stays `delegated` through refresh
   and through a consent of its own, and is refused a link with
   `interactive_session_required`; in the provider-only mode, every
   operation of the table in decision 7 refused to an API token, to a
   password-born session and to a delegated one, and accepted from one born
   of the provider, among them `POST /api/v2/api-tokens` answering an API
   token kept from before the switch `403 provider_sign_in_required`;
   Subsonic's `createUser`, `updateUser` with `password`
   and `changePassword` answering error 50; a revocation, a role change or
   a deletion still accepted from an administrator's API token kept from
   before the switch; the origin carried through the grant to the native
   session and through refresh; the boot in that mode revoking every
   session not born of the provider, delegated ones included, and spending
   every such code, and leaving the API tokens with their scopes and expiry;
   in the `migrations` target, a database at the last released schema
   holding a session already open and a code issued but not yet redeemed:
   after the upgrade, the session keeps working and refreshing as `legacy`,
   the code redeemed afterwards gives a `legacy` session, and both are
   refused an identity link until a new sign-in, which is interactive; and
   a first boot in the provider-only mode on that database revokes the
   session and spends the code; `POST /api/v2/setup` refused with the right
   token; two setup completions at once, which make one administrator and one
   link and leave no half; a `return_to` of `//evil.example`, `/\evil.example`,
   `/<tab>/evil.example` and `/a/..//evil.example`, none of which may send
   the browser off the public origin; an ID token with `alg: none`,
   an HMAC algorithm, an unknown `kid`, another `iss`, another `aud`, an
   `aud` naming the client and another beside an `azp` naming the client,
   an expired `exp`, another `nonce`; a userinfo `sub` that differs; a username claim
   naming an existing account, which must neither link nor sign in; the
   last administrator outside the admin group, who stays one; every password
   route refused in the provider-only mode before the limiter counts
   anything; the façade turned off.
   Each of these is checked to fail with its guard removed.
3. **The web client**, in the same pull request or the next: the sign-in
   button and its messages, the settings, the administration page, the setup
   page. Playwright covers the round trip against the mock server, left to
   CI.
4. **The documentation**: a section in `docs/guides/operations.md` with each
   provider's configuration — Authentik, Keycloak, Pocket ID, Authelia — the
   redirect address to register, the groups each needs, the move into the
   provider-only mode and the recovery from it; and
   `docs/compatibility/subsonic-compatibility.md` for decisions 7 and 8.
5. **The Android app**, in its repository: the browser flow, for every
   account that signs in through the provider, in either mode (decision 9).

## What is still open

- **Keeping the provider's refresh token**, to ask it at each WaveFlow
  refresh whether the person is still allowed, and end the session when not.
  Back-channel logout (OpenID Connect Back-Channel Logout 1.0) would do the
  same without a stored token, for the providers that send it.
- **RP-initiated logout for the native apps.** Decision 13 covers the web
  player; the desktop and Android apps would open the same address in the
  browser they signed in with.
- **An HMAC-signed ID token**, for an Authentik provider left without a
  signing key: accepted with the client secret as key, or refused as now
  with a message that says to choose a key.
- **An `http` issuer or public URL on the local network**, which some home
  installations run before they have certificates. Decision 2 refuses both
  outside loopback, for the replay it describes; relaxing it would need a
  reason that outweighs it.
- **A setting for trusted extra audiences**, if a provider is found that
  puts another audience in its ID tokens by default. None of the four is
  known to; the implementation checks each against a real instance.
- **`WAVEFLOW_OIDC_CLIENT_SECRET_FILE`**, for container secrets, if other
  secrets — Last.fm's — get the same form.
- **A guard against demoting the last administrator by hand**: the
  administration page refuses only demoting oneself, so two administrators
  can still demote each other to none. Decision 6 guards its own path; the
  page's is a separate fix.
