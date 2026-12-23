# Leaving `chrono` for `jiff`: what was measured, and what stays

> **Status (2026-12-23): done for the server's own code.** The server no
> longer depends on `chrono` directly. The crate stays in `Cargo.lock` through
> `waveflow-core`, `oauth2` and `openidconnect`, so RUSTSEC-2026-0543 still
> applies and its entry in `.cargo/audit.toml` stays, reworded.

> Survey of 2026-12-23, against `main` at `a93ba65b`, `chrono` 0.4.46 and
> `jiff` 1.1.1. It answers
> [#543](https://github.com/InstaZDLL/waveflow-server/issues/543).

## Why

`chrono` is unmaintained since 2026-09-14
([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)), with
no fixed version. That is a risk to schedule rather than a defect: a flaw found
in it later would have nobody to fix it. RustSec names `jiff` and `time` as the
alternatives. `jiff` was taken because it reads RFC 2822 and RFC 3339 and does
calendar arithmetic in one crate, and it is built here without its time zone
database (`default-features = false`, `std` only): every instant the server
handles is UTC, and a listener's offset arrives as a number.

## What used it

Twenty-seven call sites in fourteen files, of five kinds:

| Kind | Where | Now |
| --- | --- | --- |
| The clock, in milliseconds | `auth::authentication::now_ms` and four copies of it | `std::time::SystemTime`, in `now_ms` alone |
| An instant from milliseconds, to a year or a date | `subsonic::podcasts`, `services::statistics` | `jiff::Timestamp`, read as a UTC date |
| RFC 3339 out, and in | `subsonic::protocol` (`iso_time`, `parse_time`) | `jiff`, the output spelled by hand |
| RFC 2822 in | `remote::podcast` (a feed's dates), `remote::scrobblers` (`Retry-After`) | `jiff::fmt::rfc2822` |
| Calendar arithmetic | `services::statistics` (six and twenty-nine days, eleven months back), `services::smart_playlists` (a rule's date) | `jiff::civil::Date` |

One more site is a boundary the server does not own: `openidconnect` takes its
clock as a function returning a `chrono` instant and hands the `iat` claim back
as one. Those two lines no longer name the crate: the instant is made from
`std::time::SystemTime` and read back as one, through the conversions `chrono`
gives both ways. The comparison brings the clock to the claim's type, never the claim to the
clock's: a provider may sign an `iat` further out than a system clock holds,
on Windows notably, and that has to read as too late rather than fail a
conversion. Nothing had to be converted to or from `jiff` there, and no
function of `waveflow-core` the server calls takes or returns a `chrono`
type.

## What was measured

Both crates were run side by side over the same inputs: 20.5 million
comparisons, covering every expression above. The corpus was some seventy date
strings in the forms feeds and clients use, twenty-seven day strings, and
200,000 instants drawn between 1875 and 2128 plus the edges, each read at five
offsets and moved back by days and by months.

**Inside the calendar a library can hold, the two agree everywhere**: the date
of an instant at any offset, midnight of a date, days and months back across
month ends and leap days, the labels of a timeline, and the RFC 3339 text sent
to Subsonic clients, digit for digit.

Thirty-six comparisons differed, all at an edge:

- **`jiff` reads more.** In a feed or a `Retry-After`: the zone `UTC`, which
  RFC 2822 does not name and `chrono` refused; an unknown zone such as `CET`,
  read as UTC as the RFC says, where `chrono` read no date. In RFC 3339, which
  `parse_time` reads from Subsonic clients: seconds left out, an offset
  without its colon, a bracketed zone, the basic form `20240101T000000Z`. Each
  was an error and is now a date.
- **A leap second** (`:60`) is the second before it, where it was the second
  after.
- **The year 9999.** `jiff` holds no instant after 9999-12-30T22:00:00Z,
  and none before the year −9999; `chrono` went to ±262,000 years. An
  instant out there now reads as the epoch, as an instant past `chrono`'s own
  range already did, and a date written past that limit is refused where it
  was read. One case mattered: a smart playlist rule
  dated `9999-12-31` would have become no date at all, so a rule's midnight is
  counted from the calendar rather than through an instant, and that date
  reads as before.
- **The spelling of a year before 1** (`-0001` against `-001`), in output no
  request can produce.

Reading the two parsers' sources, after the harness, found two more that its
corpus had not held, and both narrow what is read:

- **More than nine digits of a second.** `chrono` skipped the digits past the
  ninth, `jiff` refuses the date: `2024-01-01T00:00:00.1234567890Z` was read
  and is an error, in a feed and in `parse_time`.
- **A signed year of five digits** in a smart playlist rule, `+10000-01-01`,
  was a date and is none.

**One thing had to be written by hand.** `chrono` prints UTC as `+00:00` and
`jiff` as `Z`, and `chrono` prints milliseconds as three digits or none while
`jiff` drops trailing zeros. The Subsonic wire is frozen, so `iso_time` spells
its output itself and a test holds the exact text.

Tests beside each module hold these edges: `subsonic/protocol/tests.rs`,
`remote/podcast/tests.rs`, `services/smart_playlists/tests.rs` and
`services/statistics/tests.rs`. The side-by-side harness itself is not kept: it
needs `chrono`, which is what left.

## What stays

- **`waveflow-core`** uses `chrono` at about a dozen sites: the clock, and
  the RFC 2822 and RFC 3339 dates of a feed, which the server reads with its
  own parser and not the core's. It declares the crate with the `serde`
  feature, and one public function, `release_radar::cutoff_date`, takes a
  `chrono` instant; the server does not call it. It is the desktop
  repository's to move. Neither order blocks the other, since no `chrono`
  type crosses between the two in what the server uses; the server gains nothing from the
  core's move until the two crates below move too.
- **`oauth2` 5.0 and `openidconnect` 4.1** carry `chrono` in their public
  types. Both have an open request to leave it
  ([oauth2-rs#351](https://github.com/ramosbugs/oauth2-rs/issues/351),
  [openidconnect-rs#256](https://github.com/ramosbugs/openidconnect-rs/issues/256)),
  and no release that does. Until one, `chrono` stays in the lock file, the
  advisory keeps applying, and the audit keeps its entry.

What the move bought is narrower than closing the advisory: the server's own
parsing of dates that strangers write (a feed, a `Retry-After` header, a
Subsonic parameter) no longer goes through an unmaintained crate. What is left
of `chrono` in the process reads the clock and the timestamps of an identity
provider the operator chose.
