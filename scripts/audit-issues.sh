#!/bin/sh
# Turns the verdicts of the daily advisory audit into issues, so that a
# failure is seen without anybody opening the Actions tab. Run by the `report`
# job of `.github/workflows/audit.yml`, on `main` only, with the workflow's
# own token; GitHub only, the GitLab twin has no counterpart.
#
# Three issues, each found again by its exact title among those this workflow
# opened:
#
#   Advisory audit: main              an advisory applies to main's lock file
#   Advisory audit: latest release    one applies to the released lock file
#   Advisory audit: the watch is failing   an audit could not run
#
# The first two are about security, the third about the watch itself, and
# they are kept apart because their verdicts mean different things
# (`scripts/audit-advisories.sh`):
#
#   clean      the audit ran, nothing applies: close that lock file's issue;
#   advisory   it ran, something applies: open the issue, or rewrite its body.
#              Rewritten rather than commented on, so a week of red is one
#              notification and not seven;
#   unknown    it did not run to the end. Nothing was learnt, so the lock
#              file's issue is left exactly as it is, open or not, and the
#              failure goes to the third issue. An audit that cannot reach
#              the database must never close an alert.
#
# The third issue closes once both audits ran again, whatever they found.
#
# Reads MAIN_RESULT, MAIN_VERDICT, MAIN_REPORT and the same three for RELEASE
# (the job's result, and the verdict and report its audit step handed over),
# RELEASE_TAG when a drill named one, RUN_ID, RUN_URL and GUIDE_URL, and
# GH_REPO and GH_TOKEN for `gh`. POSIX sh.

set -eu

: "${GH_REPO:?}" "${RUN_URL:?}" "${GUIDE_URL:?}"

# Only the latest run speaks. A run started again by hand days later carries
# the verdicts of the day it first ran, for the jobs that are not run again,
# and would close what a later run opened: an advisory is published against
# code that has not changed, so "the same commit" proves nothing. Runs on
# `main` take turns, so the latest is also the last to report.
latest="$(gh api "repos/$GH_REPO/actions/workflows/audit.yml/runs?branch=main&per_page=30" \
  --jq '[.workflow_runs[] | select(.event == "schedule" or .event == "workflow_dispatch")][0].id')"
if [ "$latest" != "${RUN_ID:?}" ]; then
  echo "Run $RUN_ID is not the latest audit of main ($latest is): issues left as they are."
  exit 0
fi

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

# The number of the open issue with exactly this title, or nothing. A search
# matches loosely and would adopt an issue somebody else opened, so the title
# is compared whole, among the issues the workflow's token wrote.
find_issue() {
  TITLE="$1" gh issue list --state open --author "github-actions[bot]" \
    --limit 200 --json number,title \
    --jq 'map(select(.title == env.TITLE)) | (.[0].number // empty)'
}

# $1 title, $2 file holding the body.
open_or_rewrite() {
  number="$(find_issue "$1")"
  if [ -n "$number" ]; then
    gh issue edit "$number" --body-file "$2"
    echo "$1: #$number rewritten"
  else
    gh issue create --title "$1" --body-file "$2"
  fi
}

# $1 title, $2 comment.
close_if_open() {
  number="$(find_issue "$1")"
  if [ -n "$number" ]; then
    gh issue close "$number" --comment "$2"
    echo "$1: #$number closed"
  fi
}

# $1 the report, on stdout as a fenced block.
fenced() {
  if [ -n "$1" ]; then
    # Four backticks: advisory text may hold a fence of three.
    echo '````text'
    printf '%s\n' "$1"
    echo '````'
  else
    echo "The job ended before the audit wrote anything; the run has the log."
  fi
}

# What a job concluded. Its audit step says so when it ran. A job that ended
# before that learnt nothing: it failed on the checkout or the install, or
# was cancelled, which is also how GitHub reports one that ran out of time, a
# fetch that hangs every morning for instance. Only a job that was skipped
# says nothing at all.
conclusion() {
  case "$2" in
    clean | advisory | unknown) echo "$2" ;;
    *)
      case "$1" in
        failure | success | cancelled) echo unknown ;;
        *) echo none ;;
      esac
      ;;
  esac
}

watch_failures="$workdir/watch.md"
: >"$watch_failures"
answered=0

# $1 title of the security issue, $2 what is audited, $3 result, $4 verdict,
# $5 report, $6 not empty when what was audited is not what the title names.
settle() {
  verdict="$(conclusion "$3" "$4")"
  echo "$2: $verdict"
  case "$verdict" in
    clean)
      answered=$((answered + 1))
      if [ -n "${6:-}" ]; then
        # A drill on another tag opens the issue; it cannot close it, or a
        # clean old tag would hide the latest one.
        echo "$1: $6 was audited, not the latest release, so the issue is left as it is"
      else
        close_if_open "$1" "No advisory applies any more: $RUN_URL"
      fi
      ;;
    advisory)
      answered=$((answered + 1))
      {
        echo "The daily advisory audit names $2. Last run: $RUN_URL"
        echo
        echo "What to do: $GUIDE_URL"
        echo
        echo "This issue is rewritten by each run that still finds an advisory and closed by the first that finds none. A run that cannot audit leaves it as it is."
        echo
        fenced "$5"
      } >"$workdir/body.md"
      open_or_rewrite "$1" "$workdir/body.md"
      ;;
    unknown)
      {
        echo "### $2"
        echo
        fenced "$5"
        echo
      } >>"$watch_failures"
      ;;
    *) ;;
  esac
}

settle "Advisory audit: main" "the Cargo.lock of main" \
  "${MAIN_RESULT:-}" "${MAIN_VERDICT:-}" "${MAIN_REPORT:-}"
settle "Advisory audit: latest release" "the Cargo.lock of the latest release" \
  "${RELEASE_RESULT:-}" "${RELEASE_VERDICT:-}" "${RELEASE_REPORT:-}" "${RELEASE_TAG:-}"

watch="Advisory audit: the watch is failing"
if [ -s "$watch_failures" ]; then
  {
    echo "The daily advisory audit could not run to the end, so nothing is known about the lock files below: not that they are clean, and not that they are not. Last run: $RUN_URL"
    echo
    echo "This is a failure of the watch, not an advisory: a database that could not be fetched, a tool that did not install, a malformed \`.cargo/audit.toml\`. The security issues, if any are open, were left as they were."
    echo
    echo "What to do: $GUIDE_URL"
    echo
    cat "$watch_failures"
  } >"$workdir/body.md"
  open_or_rewrite "$watch" "$workdir/body.md"
elif [ "$answered" -eq 2 ]; then
  close_if_open "$watch" "Both audits ran again: $RUN_URL"
fi
