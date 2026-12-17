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
# It exits 0 when no advisory applies, 1 when one does, and 2 when it could
# not tell: no cargo-audit, no lock file, no network.
#
#   sh scripts/audit-advisories.sh              the Cargo.lock of this checkout
#   sh scripts/audit-advisories.sh <Cargo.lock> any lock file, a release
#                                               branch's for instance
#   sh scripts/audit-advisories.sh --release    the lock file of the latest
#                                               stable tag, read from git
#
# What fails and what is ignored is `.cargo/audit.toml`, which cargo-audit
# reads by itself from the repository root: a vulnerability fails, and so does
# an unmaintained or unsound crate, unless its advisory is listed there with
# its reason. A yanked version is reported and does not fail; the reason is in
# that file.
#
# Needs cargo-audit (`cargo install cargo-audit --locked`), git for
# `--release`, and the network: the advisory database and the crates.io index
# are fetched on every run. POSIX sh otherwise.

set -eu

case "${1:-}" in
  -h | --help)
    sed -n '2,/^$/ s/^# \{0,1\}//p' "$0"
    exit 0
    ;;
esac

# An argument is relative to where the caller stands, not to the root this
# script moves to.
lockfile=""
if [ "$#" -gt 0 ] && [ "$1" != "--release" ]; then
  [ -f "$1" ] || {
    echo "$1: no such lock file" >&2
    exit 2
  }
  lockfile="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
fi

cd "$(dirname "$0")/.."

config=.cargo/audit.toml

command -v cargo-audit >/dev/null 2>&1 || {
  echo "cargo-audit is not installed: cargo install cargo-audit --locked" >&2
  exit 2
}

# Every ignored advisory says why. The line above an identifier is a comment,
# or the identifier carries one; a bare identifier is a decision nobody can
# review, and the next reader has no way to know when it stops holding.
unexplained="$(awk '
  /"RUSTSEC-[0-9]+-[0-9]+"/ {
    if (previous !~ /^[[:space:]]*#/ && $0 !~ /#/) print FILENAME ":" FNR ": " $0
  }
  { previous = $0 }
' "$config")"
if [ -n "$unexplained" ]; then
  printf '%s\n' "$unexplained" >&2
  echo "$config: an ignored advisory has no reason written above it." >&2
  exit 2
fi

workdir=""
cleanup() {
  [ -z "$workdir" ] || rm -rf "$workdir"
}
trap cleanup EXIT

if [ "${1:-}" = "--release" ]; then
  # The highest `vX.Y.Z` with no suffix: a pre-release is not what people run.
  tag="$(git tag --list 'v*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1 || true)"
  [ -n "$tag" ] || {
    echo "no stable vX.Y.Z tag in this clone; fetch the tags first" >&2
    exit 2
  }
  workdir="$(mktemp -d)"
  lockfile="$workdir/Cargo.lock"
  git show "$tag:Cargo.lock" >"$lockfile"
  subject="the Cargo.lock of $tag, the latest stable release"
elif [ -n "$lockfile" ]; then
  subject="$lockfile"
else
  lockfile="$PWD/Cargo.lock"
  subject="the Cargo.lock of this checkout"
fi

echo "Auditing $subject"

# The binary by its own name, so that no toolchain has to be installed for a
# check that compiles nothing.
workdir="${workdir:-$(mktemp -d)}"
report="$workdir/report.txt"
status=0
cargo-audit audit --color never --file "$lockfile" >"$report" 2>&1 || status=$?
cat "$report"

# Reported, not failed (.cargo/audit.toml says why). On GitHub each becomes an
# annotation on the run, so it is read without opening the log.
yanked="$(awk '
  /^Crate:/ { crate = $2 }
  /^Version:/ { version = $2 }
  /^Warning:[[:space:]]+yanked/ { print crate " " version }
' "$report" | sort -u)"
if [ -n "$yanked" ]; then
  printf '%s\n' "$yanked" | while IFS= read -r line; do
    if [ -n "${GITHUB_ACTIONS:-}" ]; then
      echo "::warning title=Yanked crate::$line is yanked from crates.io ($subject)"
    else
      echo "warning: $line is yanked from crates.io" >&2
    fi
  done
fi

# cargo-audit exits alike for an advisory and for a database it could not
# fetch or a file it could not read. Told apart by the count it ends on, so
# that a network fault is not announced as a vulnerability.
if [ "$status" -ne 0 ] &&
  ! grep -q -E '^error: [0-9]+ (vulnerabilit|denied warning)' "$report"; then
  echo "cargo-audit could not audit $subject: the error above is its own, not an advisory." >&2
  exit 2
fi

if [ "$status" -ne 0 ]; then
  echo "Advisories apply to $subject. What to do: docs/guides/releasing.md, \"The advisory watch\"." >&2
  exit 1
fi
echo "No advisory applies to $subject."
