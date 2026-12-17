# Releasing, the R2 mirror and the GitLab standby

_Written 2026-11-06, with the mirror and the standby pipeline. For the
maintainer: where a release goes, what keeps a second copy of it, and what to
do the day the GitHub repository or its account stops answering._

## Where a release goes

A tag `vX.Y.Z` (or `vX.Y.Z-suffix`) starts
[`release.yml`](../../.github/workflows/release.yml):

1. `verify` holds the tag to `Cargo.toml`, and a stable tag to its notes in
   [`docs/releases/`](../releases/).
2. The image is built per architecture and pushed by digest to GHCR and Docker
   Hub; the standalone archives are built, signed and smoke-tested
   ([`standalone.yml`](../../.github/workflows/standalone.yml),
   [`ffmpeg.yml`](../../.github/workflows/ffmpeg.yml)).
3. Once both exist, the floating tags (`latest` or `beta`) move and the GitHub
   release is published, its body written by
   [`release-notes.sh`](../../scripts/release/release-notes.sh).
4. `mirror` copies the release onto the second home described below.

## The advisory watch

An advisory is published against code that has not changed, so nothing in a
push-triggered pipeline can see it. 2.5.0 shipped `serde_json` 1.0.154 on
2026-12-05, three advisories named it on the 6th, `main` was bumped by hand on
the 12th, and 2.5.1 came out on the 17th: nobody had looked at the release, and
Dependabot, which reads `main` only, had raised nothing.

[`audit.yml`](../../.github/workflows/audit.yml) looks every day, at two lock
files: `main`'s, and the one of the latest stable tag, read out of git. Both go
through [`audit-advisories.sh`](../../scripts/audit-advisories.sh), which runs
`cargo audit` under [`.cargo/audit.toml`](../../.cargo/audit.toml):

- a vulnerability fails;
- an unmaintained or unsound crate fails until its advisory is accepted in
  that file;
- a yanked version is reported, as an annotation on the run, and does not
  fail. A crate is yanked for reasons that are not security, a released lock
  file cannot change without a release, and a yank that hides a vulnerability
  gets an advisory of its own.

The script gives one of three answers, read from cargo-audit's JSON report
rather than from its messages, and everything downstream keeps them apart:

| Exit | Meaning | What the daily run does |
| --- | --- | --- |
| 0 | The audit ran and nothing applies. | Closes that lock file's issue, if one is open. |
| 1 | The audit ran and something applies. | Opens **Advisory audit: main** or **Advisory audit: latest release** with the report, or rewrites its body. |
| 2 | The audit did not run to the end: no report, because the database could not be fetched, the tool did not install, or the list of accepted advisories is malformed. | Opens or rewrites **Advisory audit: the watch is failing**, and leaves the two others exactly as they are. |

An audit that cannot reach the database has learnt nothing, so it never closes
an alert and is never counted as a pass. The third issue closes once both
audits ran again, whatever they found. An issue is rewritten rather than
commented on, so a week of red is one notification.

The issues are written by [`audit-issues.sh`](../../scripts/audit-issues.sh)
with the workflow's own token, so there is no secret to keep. That token can
write issues in one job only, which runs for the schedule or a run started by
hand, on `main`, and never for a pull request. Runs on `main` take turns
instead of overlapping, and only the latest one writes, so two cannot open the
same issue, and a run started again days later cannot close what a newer one
opened. A job that runs out of time counts as an audit that did not run. GitHub turns a scheduled workflow off after sixty
days without a commit to the repository; it says so by mail, and the Actions
tab turns it back on.

The same workflow runs on a pull request that touches `Cargo.lock` or the
guard itself (`.cargo/audit.toml`, the two scripts, the workflow,
`.gitlab-ci.yml`), on that pull request's lock file alone and with no issue.

Only the latest stable release is watched. An older line that is still
supported is audited by hand, with the last commands below.

### Accepted advisories

An entry of `ignore` in `.cargo/audit.toml` is a risk somebody read and
accepted. The comment block above its identifier carries the reason,
`Tracking:` when the way out is followed somewhere, `Reviewed:` with the date
it was last checked, and `Review again when:` with what would make the reason
stop holding. The script refuses an entry that lacks the reason or either of
the last two, a date that is none or is in the future, and an identifier that
is not alone on its line in double quotes; and it stops if cargo-audit skipped
more advisories than it checked.

A review older than 180 days fails the daily run, as an advisory would, until
somebody reads the reason against the code again and moves the date; on a pull
request it only warns. Three are accepted today: `rsa`
(RUSTSEC-2023-0071, no RSA private key is used), `chrono` (RUSTSEC-2026-0543,
unmaintained, followed by
[#543](https://github.com/InstaZDLL/waveflow-server/issues/543)) and `paste`
(RUSTSEC-2024-0436, unmaintained, a compile-time macro of `lofty`). The file
is the list; this sentence is dated 2026-12-17.

### A drill

`gh workflow run audit.yml -f release-tag=v2.5.0` audits a tag known to fail:
**Advisory audit: latest release** opens, a second such run rewrites it, and a
run without the tag closes it. A run that names a tag never closes that
issue, so a clean old tag cannot hide the latest one. Worth doing after any change to the workflow or
to `audit-issues.sh`, since the part that writes issues only runs on `main`
and no pull request can exercise it.

### When it fails

If the issue is **the watch is failing**, read the run's log: nothing is known
about the lock files until an audit runs again, and `gh workflow run
audit.yml` starts one. Otherwise:

1. **Read the advisory against the server's code**, not only the crate's
   name: what the flaw needs, and whether a request, a file or a remote answer
   can bring it. The 2.5.1 notes are the model, including what was not
   verified.
2. **Fix `main`**: `cargo update -p <crate> --precise <version>`, through a
   pull request like any other change. If no fixed version exists, or the flaw
   cannot reach the server, add the identifier to `.cargo/audit.toml` with
   its block, in a pull request as well: an acceptance is a decision, and it
   is reviewed.
3. **If the release is named too, release a fix**, from a branch of that line
   and not from `main`, which carries unreleased work:
   - `release/X.Y`, cut from the tag `vX.Y.Z` if the branch does not exist
     yet;
   - the same `cargo update` there, the version bumped in `Cargo.toml`, the
     notes in `docs/releases/vX.Y.(Z+1).md`, through a pull request against
     that branch (2.5.1 was #541 against `release/2.5`);
   - check the branch before tagging, from a checkout of `main`, since the
     branch may predate the script:
     `sh scripts/audit-advisories.sh <path to the branch's Cargo.lock>`;
   - a signed tag on the merged commit, which starts `release.yml` as any
     other tag does;
   - then carry the changelog entry and the notes over to `main`.
4. **Check that the issues closed.** The next daily run does it, or
   `gh workflow run audit.yml` at once.

```bash
cargo install cargo-audit --locked
sh scripts/audit-advisories.sh              # this checkout's Cargo.lock
sh scripts/audit-advisories.sh --release    # the latest stable tag's
sh scripts/audit-advisories.sh --release v2.4.0   # that tag's
sh scripts/audit-advisories.sh <Cargo.lock> # any other, a release branch's
```

## The second home

Everything a release is, kept where the GitHub account's fate does not reach:

| What | Where | Kept current by |
| --- | --- | --- |
| The code and every signed tag | [`gitlab.com/waveflow-groupe/waveflow-server`](https://gitlab.com/waveflow-groupe/waveflow-server), private | [`mirror-gitlab.yml`](../../.github/workflows/mirror-gitlab.yml), on every push to `main` and every tag |
| waveflow-core, the one git dependency | `gitlab.com/waveflow-groupe/WaveFlow`, the desktop app's backup | the desktop repository |
| The archives, the FFmpeg sources, `SHA256SUMS` | `https://download.waveflow.app/server/releases/<tag>/`, the R2 bucket `waveflow-releases` | `release.yml`'s `mirror` job |
| The channel manifests the update check reads ([RFC-028](../rfcs/RFC-028-update-check.md)) | `https://download.waveflow.app/server/stable.json` and `beta.json` | `mirror`, after the files; never moved backwards |
| The release pages | `RELEASE-NOTES.md` beside the files on R2, as GitHub showed the page when it was mirrored, generated list included; and the GitLab project's releases, linking to R2 | `mirror`; the GitLab page only when `GITLAB_API_TOKEN` is set (see below) |
| The image | Docker Hub, `instazdll/waveflow-server`: a separate account | the release itself |

The bucket is shared with the desktop app, which owns `releases/<tag>/` and the
channel manifests at its root. The server keeps to `server/`: both repositories
tag `v2.x`, and a shared prefix would let one overwrite the other.
[`publish-r2.sh`](../../scripts/release/publish-r2.sh) uploads, then reads
every file back through the public domain and checks it against `SHA256SUMS`,
so a mirror that answers wrongly fails the job instead of passing silently.

Every release from 2.0.0-beta.0 to 2.1.2 was copied on 2026-11-06: the GitLab
releases exist for all eight, and R2 holds the archives of the four that have
some (2.1.0-rc.1 onwards; earlier releases shipped the image only).

### Secrets and variables on GitHub

| Name | Kind | Without it |
| --- | --- | --- |
| `GITLAB_DEPLOY_KEY` | secret | `mirror-gitlab.yml` says so and pushes nothing. The private half of a deploy key with write access to the GitLab project, allowed to push the protected `main` (force included) and to create the protected `v*` tags. |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | secrets | All four absent: `mirror` says so and skips. Some of them only: it fails, a half-configured mirror being a mistake. |
| `R2_ACCOUNT_ID`, `R2_BUCKET` | secrets | as above |
| `GITLAB_API_TOKEN` | secret, optional | The GitLab release page is skipped; the files are still mirrored. |
| `R2_PUBLIC_URL`, `GITLAB_PROJECT`, `GITLAB_REPOSITORY` | variables, optional | `https://download.waveflow.app`, `waveflow-groupe/waveflow-server`, its SSH address |

The R2 token is created once, in the Cloudflare dashboard: R2 → Manage API
tokens → Create, **Object Read & Write**, applied to the `waveflow-releases`
bucket alone. Its Access Key ID and Secret Access Key are the first two
secrets; the account id (R2 overview) and `waveflow-releases` the other two.

`GITLAB_API_TOKEN` stays unset on the Free tier: a project access token, the
only token scoped to the one project, is a paid feature on GitLab.com, and a
personal token with the `api` scope would open every project of the account.
Nothing is lost without it. The release pages are rebuilt from what the mirror
already holds — the page in `RELEASE-NOTES.md`, or failing that the tag's
`docs/releases/`, and the R2 files — with the commands under
[Switching to GitLab](#switching-to-gitlab). The R2 copy is the page at the
time of the release: an edit made on GitHub afterwards reaches it only when
`mirror` is run again for that tag.

## The standby pipeline

[`.gitlab-ci.yml`](../../.gitlab-ci.yml) is the twin of the GitHub workflows:
the checks of `ci-rust.yml`, `ci-web.yml` and `ci-image.yml` on a merge request
and on `main`, the advisory audit of `audit.yml` on a schedule, and on a tag what `release.yml`, `standalone.yml` and
`ffmpeg.yml` do, publishing to GitLab's registry, Docker Hub, R2 and a GitLab
release. The release logic it shares with GitHub lives in `scripts/release/`
and `packaging/`, so the two cannot drift apart on what a release is.

It does not run today. The backup has CI/CD turned off in its settings, and the
mirror pushes with `ci.skip`, so the minutes of the Free tier stay untouched.
`glab ci lint` is the check it gets until then; the first real run is the day
of the switch, which is why the first thing that day is a pipeline on `main`.

Three things differ from GitHub on purpose:

- **waveflow-core is fetched from GitLab.** `Cargo.lock` names
  `github.com/InstaZDLL/WaveFlow`, which goes with the account. Each job that
  compiles redirects that URL to `CORE_MIRROR_PATH` with git's `insteadOf` and
  makes cargo fetch through git (`CARGO_NET_GIT_FETCH_WITH_CLI`); the image
  build gets the same redirect as the BuildKit secret `gitconfig`, which the
  `Dockerfile` reads when it is there and ignores when it is not. The lock file
  and its revision do not change. While the desktop project is private, the
  job token reads it because that project lists this one in its job token
  allowlist (set on 2026-11-06).
- **R2 is the only download host**, so a missing R2 variable fails the release
  instead of skipping, and the GitLab release links to R2.
- **The archives' `SOURCE.txt` links GitLab.** `pack.sh` and `build.sh` read
  `WAVEFLOW_SOURCE_TREE`, `WAVEFLOW_SOURCE_BLOB` and `WAVEFLOW_CORE_TREE`, which
  the pipeline points at the GitLab projects: the AGPL source offer must not
  send a reader to a host that is gone.

## Switching to GitLab

### Before, while GitHub still answers

- **Import the issues and pull requests** if they matter: GitLab's importer
  (New project → Import project → GitHub) reads GitHub's API with your token,
  so it cannot run after the account is gone. The mirror carries code and tags,
  not issues.
- **Set the four R2 secrets**, so every release from now on is already on R2.
- Keep the desktop app's backup current too: the server's pipeline compiles the
  waveflow-core revision `Cargo.lock` pins, and that revision must be on GitLab.

### The day of the switch

1. **Stop the mirror before anything is committed on GitLab.** It pushes
   `main` with `--force`: a GitHub that came back, or a run still queued, would
   put GitHub's `main` over the first GitLab commits. Remove the deploy key on
   GitLab (Settings → Repository → Deploy keys, "GitHub Actions mirror"), which
   works whether GitHub answers or not; if it does, also delete the
   `GITLAB_DEPLOY_KEY` secret, disable `mirror-gitlab.yml` and cancel its runs.
2. **Make both projects public** — `waveflow-server` and the desktop's — since
   the archives' source offer and the core dependency point at them.
3. **Re-point the source offer of the archives already out.** Those built on
   GitHub name `github.com/InstaZDLL/waveflow-server/tree/<tag>` and
   `github.com/InstaZDLL/WaveFlow/tree/<revision>` in their `SOURCE.txt`, and
   no switch can rewrite a file people downloaded. The same tags and revisions
   are on GitLab under the same names: say so where those readers look — the
   GitLab release pages, the README and the website — with the two GitLab
   addresses (`…/waveflow-server/-/tree/<tag>`,
   `…/WaveFlow/-/tree/<revision>`).
4. **Turn CI/CD on** (Settings → General → Visibility → CI/CD), on the server's
   project.
5. **Set the variables** (Settings → CI/CD → Variables), **protected**, masked
   where GitLab accepts it. The `v*` tags are already protected, so a tag
   pipeline receives them:

   | Variable | Required for |
   | --- | --- |
   | `DOCKERHUB_USERNAME`, `DOCKERHUB_TOKEN` | the image |
   | `SIGNTOOL_PFX_BASE64`, `SIGNTOOL_PFX_PASSWORD` | the Windows archive |
   | `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `R2_ACCOUNT_ID`, `R2_BUCKET` | the release: R2 is the only host |
   | `MACOS_X86_64_RUNNER_TAG`, `MACOS_ARM64_RUNNER_TAG`, `LINUX_ARM64_RUNNER_TAG` | only to point at runners of your own |
   | `CORE_MIRROR_PATH`, `WAVEFLOW_CORE_TREE` | only if the desktop project's path changes |

6. **Runners.** Linux amd64 and arm64 and Windows are hosted on every tier.
   macOS is not on the Free tier: apply to the GitLab for Open Source program
   (a public AGPL project qualifies; it brings the macOS runners and a lower
   cost factor) or register `gitlab-runner` with the shell executor on a Mac.
   The hosted Macs are Apple silicon only. The Intel archive needs an Intel Mac
   of your own: register its runner with the tag `macos-x86_64`, the default of
   `MACOS_X86_64_RUNNER_TAG`, or set that variable to the tag the runner has.
   The two must match exactly; until they do, the Intel jobs wait for a runner
   and the release waits with them, since nothing is published half done.
   Compute minutes are the other limit: 400 a month on Free do not cover one
   release.
7. **Run a pipeline on `main`** (Build → Pipelines → Run pipeline) and read it
   to the end before tagging anything. Run by hand on `main`, it runs every
   check whatever changed.
8. **Schedule the advisory audit** (Build → Pipeline schedules): daily, on
   `main`. The `advisories` job is the only one a schedule runs, and it audits
   both lock files as [the watch](#the-advisory-watch) does on GitHub. A failed
   scheduled pipeline is mailed to the owner of the schedule; no issue is
   opened.
9. **Recreate any release page the backup lacks**, with a personal access token
   (`api` scope, short expiry, revoked afterwards). The page is the one kept
   on R2 when there is one, GitHub's generated list and hand edits included;
   only when R2 answers that there is none (404) is it written again from the
   tag's notes, and any other answer stops the loop, since a page created from
   the fallback is not rewritten by a second run. The scripts are this
   checkout's, run inside a worktree of each tag, since a tag older than them
   does not carry them, and each tag gets its own empty folder of files:

   ```bash
   export GITLAB_PROJECT=waveflow-groupe/waveflow-server GITLAB_API_TOKEN=<token>
   tools="$PWD/scripts/release"
   r2=https://download.waveflow.app/server/releases
   for tag in v2.1.3 v2.1.4; do
     work="$(mktemp -d)/$tag"
     git worktree add --detach "$work" "$tag" || break
     mkdir "$work/release-assets"
     (cd "$work/release-assets" &&
       curl -fsSO "$r2/$tag/SHA256SUMS" &&
       awk '{print $2}' SHA256SUMS | xargs -I{} curl -fsSO "$r2/$tag/{}" &&
       sha256sum -c SHA256SUMS --quiet) &&
     (cd "$work" &&
       code=$(curl -sS -o notes.md -w '%{http_code}' "$r2/$tag/RELEASE-NOTES.md") &&
       case "$code" in
         200) ;;
         404) sh "$tools/release-notes.sh" "$tag" "$r2/$tag" \
                registry.gitlab.com/waveflow-groupe/waveflow-server instazdll/waveflow-server \
                > notes.md || [ $? -eq 10 ] ;;
         *) echo "$tag: RELEASE-NOTES.md answered $code; stopping" >&2; false ;;
       esac &&
       python3 "$tools/gitlab-release.py" "$tag" notes.md release-assets "$r2/$tag")
     status=$?
     # Removed whatever happened, so a stop leaves no worktree behind.
     git worktree remove --force "$work"
     [ "$status" -eq 0 ] || { echo "stopped at $tag" >&2; break; }
   done
   ```

10. **Release by tagging**: bump `Cargo.toml`, write `docs/releases/<tag>.md`,
   push a signed tag. The pipeline does the rest.

### What does not come across

| On GitHub | On GitLab |
| --- | --- |
| `ghcr.io/instazdll/waveflow-server` | Gone with the account. Docker Hub keeps every version, and new ones go to GitLab's registry too. Point the README's and `operations.md`'s pull commands at Docker Hub. |
| The README's release, issue and discussion links; the landing site's download button | Point them at GitLab and `download.waveflow.app`. |
| The lrclib User-Agent names the GitHub repository (`src/remote/lrclib/mod.rs`) | Harmless; change it in the next release. |
| The DCO check, CodeQL, the PR labeller, the cache cleanup, Dependabot, CodeRabbit | Not ported. GitLab's own SAST and dependency scanning, and Renovate, are the nearest replacements; the DCO sign-off can be enforced by a push rule (paid) or a job. |
| `workflow_dispatch` retries of a tag | Run a pipeline by hand on the tag's ref. |
