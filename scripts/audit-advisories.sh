#!/bin/sh
# Audits a Cargo.lock against the RustSec advisory database.
#
# 2.5.0 shipped serde_json 1.0.154, and three advisories named it the day
# after (RUSTSEC-2026-0649, -0650 and -0659). `main` was bumped by hand six
# days later, and nobody looked at the release, which stayed exposed for
# eleven. Nothing was watching: Dependabot raised no alert, and it reads
# `main` only. This script is what the daily watch
# (`.github/workflows/audit.yml`, and its twin in `.gitlab-ci.yml`) runs on
# both lock files.
#
#   sh scripts/audit-advisories.sh              the Cargo.lock of this checkout
#   sh scripts/audit-advisories.sh <Cargo.lock> any lock file, a release
#                                               branch's for instance
#   sh scripts/audit-advisories.sh --release    the lock file of the latest
#                                               stable tag, read from git
#   sh scripts/audit-advisories.sh --release <tag>   the lock file of that tag
#
# Three answers, and the difference between the last two is the point:
#
#   0  the audit ran and nothing applies;
#   1  the audit ran and something does: an advisory, or an accepted one whose
#      review is overdue where that is enforced;
#   2  the audit did not run to the end: no cargo-audit, no lock file, a
#      database that could not be fetched, a malformed list of exceptions.
#      Nothing was learnt, so nothing may be concluded, least of all that the
#      lock file is clean.
#
# What fails and what is accepted is `.cargo/audit.toml`, which cargo-audit
# reads by itself from the repository root: a vulnerability fails, and so does
# an unmaintained or unsound crate, unless its advisory is listed there with
# its reason. A yanked version is reported and does not fail; the reason is in
# that file.
#
# `AUDIT_ENFORCE_REVIEW=1` makes an accepted advisory whose `Reviewed:` date
# is older than `AUDIT_REVIEW_DAYS` (180) fail instead of warn. The daily
# watch sets it; a pull request does not, so that a date that ran out
# overnight is not charged to somebody's dependency bump.
#
# Needs cargo-audit (`cargo install cargo-audit --locked`), git for
# `--release`, and the network: the advisory database and the crates.io index
# are fetched on every run. POSIX sh otherwise; the review dates need a `date`
# that can subtract days, GNU's or BSD's.

set -eu

# A command of this script that fails ends it under `set -e` with that
# command's status, most often 1: the answer that means "an advisory
# applies". Only the last lines of the script may say that, so anything else
# leaves as 2. Set before the first command that can fail.
workdir=""
decided=0
leave() {
  code=$?
  [ -z "$workdir" ] || rm -rf "$workdir"
  if [ "$code" -eq 1 ] && [ "$decided" -ne 1 ]; then
    echo "audit-advisories.sh stopped on an error of its own: nothing is known." >&2
    exit 2
  fi
}
trap leave EXIT

case "${1:-}" in
  -h | --help)
    sed -n '2,/^$/ s/^# \{0,1\}//p' "$0"
    exit 0
    ;;
esac

annotate() {
  # $1 title, $2 message. An annotation on the run where GitHub reads them, a
  # line on stderr anywhere else.
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    echo "::warning title=$1::$2"
  else
    echo "warning: $2" >&2
  fi
}

# An argument is relative to where the caller stands, not to the root this
# script moves to.
mode=checkout
lockfile=""
tag=""
case "${1:-}" in
  "") ;;
  --release)
    mode=release
    tag="${2:-}"
    ;;
  -*)
    echo "$1: unknown option; --help says what there is" >&2
    exit 2
    ;;
  *)
    [ -f "$1" ] || {
      echo "$1: no such lock file" >&2
      exit 2
    }
    mode=file
    lockfile="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
    ;;
esac

cd "$(dirname "$0")/.."

config=.cargo/audit.toml
workdir="$(mktemp -d)"

command -v cargo-audit >/dev/null 2>&1 || {
  echo "cargo-audit is not installed: cargo install cargo-audit --locked" >&2
  exit 2
}

# Every accepted advisory says why, when it was last read and what would
# reopen it, in the comment block right above its identifier. A blank line
# ends a block, so one entry cannot borrow the fields of the one before, and
# an identifier is alone on its line, in double quotes, so none can slip past
# the check beside another. This prints `problem <line>: <what>` for an entry
# that is not whole, and `reviewed <id> <date>` for each one that is.
today="$(date -u +%Y-%m-%d)"
exceptions="$(awk -v today="$today" '
  # The days of a month, so that 2026-02-31 is no more a date than 2026-13-01:
  # it would sort after every real day of February and expire late.
  function days_in(year, month) {
    if (month == 2) return (year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)) ? 29 : 28
    return (month == 4 || month == 6 || month == 9 || month == 11) ? 30 : 31
  }
  function check(id,    date, year, month, day) {
    if (first == "" || first ~ /(Tracking|Reviewed|Review again when):/)
      print "problem " FNR ": " id " has no reason above it"
    if (!match(block, /Reviewed: [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]/))
      print "problem " FNR ": " id " has no \"Reviewed: YYYY-MM-DD\" above it"
    else {
      date = substr(block, RSTART + 10, 10)
      year = substr(date, 1, 4) + 0
      month = substr(date, 6, 2) + 0
      day = substr(date, 9, 2) + 0
      if (month < 1 || month > 12 || day < 1 || day > days_in(year, month))
        print "problem " FNR ": " id " was reviewed on " date ", which is no date"
      else if (date > today)
        print "problem " FNR ": " id " was reviewed on " date ", which is not yet"
      else
        print "reviewed " id " " date
    }
    if (block !~ /Review again when: [^ ]/)
      print "problem " FNR ": " id " has no \"Review again when:\" above it"
  }
  /^[[:space:]]*#/ {
    if (first == "") first = $0
    block = block " " $0
    next
  }
  /RUSTSEC-/ {
    if ($0 !~ /^[[:space:]]*"RUSTSEC-[0-9]+-[0-9]+",?[[:space:]]*$/)
      print "problem " FNR ": one identifier a line, in double quotes, and nothing else"
    else {
      id = $0
      sub(/^[^"]*"/, "", id)
      sub(/".*$/, "", id)
      check(id)
    }
  }
  { block = ""; first = "" }
' "$config")"
problems="$(printf '%s\n' "$exceptions" | sed -n "s|^problem |$config:|p")"
if [ -n "$problems" ]; then
  printf '%s\n' "$problems" >&2
  echo "$config: an accepted advisory must say why, when it was reviewed and when to review it again." >&2
  exit 2
fi

case "$mode" in
  release)
    if [ -n "$tag" ]; then
      case "$tag" in
        v[0-9]*) ;;
        *)
          echo "$tag: not a release tag" >&2
          exit 2
          ;;
      esac
      subject="the Cargo.lock of $tag"
    else
      # The highest `vX.Y.Z` with no suffix: a pre-release is not what people
      # run.
      tag="$(git tag --list 'v*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1 || true)"
      [ -n "$tag" ] || {
        echo "no stable vX.Y.Z tag in this clone; fetch the tags first" >&2
        exit 2
      }
      subject="the Cargo.lock of $tag, the latest stable release"
    fi
    lockfile="$workdir/Cargo.lock"
    git show "refs/tags/$tag:Cargo.lock" >"$lockfile" || {
      echo "$tag: no such tag here, or no Cargo.lock in it" >&2
      exit 2
    }
    ;;
  file) subject="$lockfile" ;;
  *)
    lockfile="$PWD/Cargo.lock"
    subject="the Cargo.lock of this checkout"
    ;;
esac

echo "Auditing $subject"

# The verdict is read from the JSON report, not from the exit status or the
# wording of a message: cargo-audit exits alike for an advisory and for a
# database it could not fetch, and words change between versions. It writes
# the report only once the database is fetched and the lock file read, so no
# report means no audit. The binary is called by its own name, so that no
# toolchain has to be installed for a check that compiles nothing.
json="$workdir/report.json"
status=0
cargo-audit audit --json --file "$lockfile" >"$json" 2>"$workdir/stderr" || status=$?

if ! grep -q -E '"vulnerabilities":\{"found":(true|false),"count":[0-9]' "$json"; then
  cat "$workdir/stderr" >&2
  echo "cargo-audit wrote no report for $subject (exit $status): nothing was audited, and nothing is known." >&2
  exit 2
fi

# The same audit again for people to read, against the database the first
# run fetched. Its exit status says nothing the report has not said.
cargo-audit audit --no-fetch --color never --file "$lockfile" 2>&1 || true

sed -n 's/.*"database":{"advisory-count":\([0-9]*\),"last-commit":"\([0-9a-f]*\)","last-updated":"\([^"]*\)".*/Advisory database: \1 advisories, commit \2 of \3/p' "$json"

# cargo-audit must have skipped exactly the advisories the check above read.
# One more would be an entry that reached it without being checked: written
# in a form the check does not know, or in a file it does not read.
checked="$(printf '%s\n' "$exceptions" | grep -c '^reviewed ' || true)"
skipped="$(sed -n 's/.*"ignore":\[\([^]]*\)\].*/\1/p' "$json" | grep -o 'RUSTSEC-[0-9]*-[0-9]*' | wc -l)"
if [ "$checked" -ne "$skipped" ]; then
  echo "cargo-audit skipped $skipped advisories and $config accounts for $checked: an acceptance escaped the check." >&2
  exit 2
fi

# A key of the report cannot be met inside one of its strings: a quote there
# is written `\"`. So these are the fields themselves. Each test leans
# towards a finding: a count that is not 0, a `found` that is not false, a
# list of that kind that is not empty.
verdict=0
vulnerabilities="$(sed -n 's/.*"vulnerabilities":{"found":[a-z]*,"count":\([0-9]*\).*/\1/p' "$json")"
if [ "$vulnerabilities" != 0 ] || ! grep -q '"vulnerabilities":{"found":false,' "$json"; then
  echo "$vulnerabilities vulnerability(ies) apply to $subject." >&2
  verdict=1
fi
for kind in unmaintained unsound; do
  if grep -q -E "\"$kind\"[[:space:]]*:[[:space:]]*\[[[:space:]]*\{" "$json"; then
    echo "A crate of $subject is $kind and its advisory is not accepted in $config." >&2
    verdict=1
  fi
done
if [ "$verdict" -eq 0 ] && [ "$status" -ne 0 ]; then
  cat "$workdir/stderr" >&2
  echo "cargo-audit exited $status with a report that names nothing: not understood, so not called clean." >&2
  exit 2
fi

# Reported, not failed ($config says why).
grep -o '"kind":"yanked","package":{"name":"[^"]*","version":"[^"]*"' "$json" |
  sed 's/.*"name":"\([^"]*\)","version":"\([^"]*\)"/\1 \2/' | sort -u |
  while IFS= read -r crate; do
    annotate "Yanked crate" "$crate is yanked from crates.io ($subject)"
  done

# An acceptance is dated, and the date runs out.
days="${AUDIT_REVIEW_DAYS:-180}"
cutoff="$(date -u -d "$days days ago" +%Y-%m-%d 2>/dev/null || date -u -v-"$days"d +%Y-%m-%d 2>/dev/null || true)"
if [ -z "$cutoff" ]; then
  annotate "Review dates not checked" "this date cannot subtract days, so no Reviewed: date of $config was compared"
else
  overdue="$(printf '%s\n' "$exceptions" | awk -v cutoff="$cutoff" '$1 == "reviewed" && $3 < cutoff { print $2 " (" $3 ")" }')"
  if [ -n "$overdue" ]; then
    printf '%s\n' "$overdue" | while IFS= read -r entry; do
      annotate "Accepted advisory to review" "$entry was last reviewed more than $days days ago: read its reason in $config again and move the date, or remove it"
    done
    if [ "${AUDIT_ENFORCE_REVIEW:-}" = 1 ]; then
      echo "An accepted advisory of $config is overdue for review." >&2
      verdict=1
    fi
  fi
fi

decided=1
if [ "$verdict" -ne 0 ]; then
  echo "The audit fails for $subject. What to do: docs/guides/releasing.md, \"The advisory watch\"." >&2
  exit 1
fi
echo "No advisory applies to $subject."
