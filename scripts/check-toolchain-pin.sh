#!/bin/sh
# Holds every place that names the Rust compiler to `rust-toolchain.toml`.
#
# The channel there is the compiler of every check, build and release. The
# workflows name it again rather than read the file, so a runner installs one
# toolchain instead of two, and so do the Rust images and the GitLab standby.
# A place left behind on a bump stays green while it quietly builds under
# another compiler; this script makes it fail instead.
#
# - every `toolchain:` input in `.github/workflows/` is the channel;
# - every `rust:` image in the Dockerfile, the workflows and `.gitlab-ci.yml`
#   is tagged with the channel;
# - `RELEASE_RUST` in `.gitlab-ci.yml` is the channel;
# - `rust-version` in Cargo.toml, and the README's badge and requirement, are
#   its `major.minor`.
#
# `sh scripts/check-toolchain-pin.sh`, from anywhere: it moves to the
# repository root first. POSIX sh and coreutils only, no network.

set -eu

cd "$(dirname "$0")/.."

channel="$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' rust-toolchain.toml | head -1)"
case "$channel" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *)
    echo "rust-toolchain.toml: channel must be an exact version such as 1.100.1, found '${channel}'" >&2
    exit 1
    ;;
esac
minor="${channel%.*}"

failures=0
fail() {
  echo "$1" >&2
  failures=$((failures + 1))
}

# The two scans below run their loops in a pipeline, a subshell whose counter
# the script never sees. Each prints one line per place left behind instead,
# collected here and counted: no temporary file, so nothing a co-user of the
# machine could have planted in its place.
report() {
  if [ -n "$1" ]; then
    printf '%s\n' "$1" >&2
    failures=$((failures + $(printf '%s\n' "$1" | wc -l)))
  fi
}

# Every `toolchain:` input, whatever it is quoted with.
report "$(
  for file in .github/workflows/*.yml; do
    grep -n '^[[:space:]]*toolchain:' "$file" | while IFS= read -r line; do
      value="$(printf '%s\n' "$line" | sed 's/^[0-9]*:[[:space:]]*toolchain:[[:space:]]*//; s/[[:space:]]*#.*$//; s/^"\(.*\)"$/\1/; s/^'"'"'\(.*\)'"'"'$/\1/')"
      if [ "$value" != "$channel" ]; then
        echo "$file:${line%%:*}: toolchain '$value', not $channel"
      fi
    done
  done
)"

# Every Rust image: `rust:<tag>`, digest or not, and a floating tag such as
# `rust:stable` or `rust:latest` along with the rest. A tag is at least one
# character, so `rust:` in prose or in a sed pattern is no image.
images="$(grep -n -o -E 'rust:[A-Za-z0-9._-]+' Dockerfile .gitlab-ci.yml .github/workflows/*.yml || true)"
if [ -z "$images" ]; then
  fail "no rust: image found; the Dockerfile's builder at least should name one"
fi
report "$(
  printf '%s\n' "$images" | while IFS= read -r found; do
    [ -n "$found" ] || continue
    tag="${found##*rust:}"
    case "$tag" in
      "$channel"-*) ;;
      *) echo "$found: image tag '$tag' does not start with $channel-" ;;
    esac
  done
)"

release_rust="$(sed -n 's/^[[:space:]]*RELEASE_RUST:[[:space:]]*"\{0,1\}\([^"[:space:]]*\)"\{0,1\}.*/\1/p' .gitlab-ci.yml | head -1)"
[ "$release_rust" = "$channel" ] ||
  fail ".gitlab-ci.yml: RELEASE_RUST '$release_rust', not $channel"

rust_version="$(sed -n '/^\[package\]/,/^\[/ s/^rust-version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml | head -1)"
[ "$rust_version" = "$minor" ] ||
  fail "Cargo.toml: rust-version '$rust_version', not $minor"

grep -q "badge/rust-${minor}%2B-" README.md ||
  fail "README.md: the Rust badge does not say ${minor}+"
grep -q "Requires \*\*Rust ${minor}+\*\*" README.md ||
  fail "README.md: the build requirement does not say Rust ${minor}+"

if [ "$failures" -gt 0 ]; then
  echo "$failures place(s) do not name Rust $channel (rust-toolchain.toml)." >&2
  exit 1
fi
echo "Every place names Rust $channel."
