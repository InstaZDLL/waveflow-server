# Redesigning the web client: a plan

> Survey of 2026-12-29, taken read-only against `main` at `c69651cb`
> (2.6.0-beta.1) and against the prototype at commit `796dbef` of a separate,
> private repository. No code was modified.
>
> **Status as of 2026-12-31:** steps 0 to 8 are built, and step 9, the campaign
> before the tag, has been run: what it measured and found is at the end of §6.
> §1 to §4 describe the client as it stood on
> 2026-12-29. Revised that day after an outside review, each
> of whose findings was checked against the code: bookmarks exist and stay,
> history cannot name a playlist, no preset is dropped, and an inventory step
> comes first.

## 1. Why

The client works and is held by forty Playwright specs, but it reads as
crowded. What was reported on 2026-12-29, in front of a real library:

- the rail packs four tiles and thirteen entries into one column with no air
  between them, while the page beside it has room to spare;
- the buttons, the play control among them, look like form controls rather
  than a player's;
- Songs has no search. That is a decision recorded in
  `pages/library/songs-page.tsx` (the page holds two hundred rows of twenty
  thousand, and filtering them would call the rest absent), but the way to
  `/search` is one tile among four and nobody finds it;
- a podcast opens from its "Episodes" button only, not from its card;
- a station the directory lists over `http` cannot be added from a page served
  over `https`, with no way out offered.

There is a structural reason as well. The styles were, when this plan was
written, three generations laid one over the other — `styles.css`, `fluid.css`, `refresh.css`, 8,755 lines in
thirty-one parts, the later ones overriding the earlier — so every visual
change had to be made against all three. A redesign is the occasion to end up
with one.

## 2. The prototype, and what it is

A design study exists: a single-page demo of the whole client, both themes, at
390, 768 and 1,440 px, with its own Playwright and axe checks. It is the
reference for this plan.

What can be taken from it:

- **Its look.** A rail of plain entries with air between them; a top bar with
  history arrows, one search field (`Ctrl K`), the theme toggle and the
  account; a player bar with a round, filled play control; banner headers on a
  playlist and on the home page; song rows that end in a heart and one `…`
  menu instead of five controls.
- **Its stylesheets.** 1,861 lines of plain CSS over a dozen custom
  properties, no utility framework in the markup. They port almost as they
  are.
- **Its information architecture.** Three places instead of one long rail:
  the music (home, favourites, queue, the library, the account's playlists),
  an *Explore* hub of tiles (genres, mixes, random, statistics, folders,
  radio, podcasts, offline, now playing, history), and a *Manage* area with
  its own rail (overview, import, the maintenance sections, the server's
  administration).

What cannot:

- **Its code.** It is Vue on Nuxt UI; the client is React 19 on TanStack
  Router and Query. Every component is rewritten.
- **Its data.** Everything is simulated in memory. A screen of the prototype
  proves a layout, never that the API can feed it.
- **Its language.** It is French only. The client ships nine locales, typed
  against the English source.
- **Its routes.** It uses French paths with aliases. The client's addresses do
  not change: they are bookmarked, linked from the guides and named in the
  e2e suite.

Things the prototype shows that the server does not have are listed in §3 as
decisions, not assumed.

## 3. Decisions to take first

Each changes the shape of the work. A recommendation is given; none is taken.

1. **The themes.** The client has fourteen presets (`design-tokens/themes.ts`),
   each checked for contrast by a test. The prototype has one light and one
   dark palette. *Recommended:* the prototype's pair becomes the default light
   and dark, and all fourteen presets stay under the identifiers they have.
   An account's choice is stored in the browser under `waveflow.theme`, so a
   preset that vanished would silently change what somebody picked. An accent
   that fails the contrast test over the new surfaces is adjusted until it
   passes; if one ever has to go, it goes with an explicit mapping onto
   another.
2. **The fonts.** The prototype sets headings in Manrope and text in DM Sans.
   The client already ships DM Sans, and Playfair Display for the editorial
   pages. *Recommended:* add Manrope, drop Playfair with the pages' old look.
3. **The icons.** The client draws its own set (`components/layout/icons.tsx`);
   the prototype uses Lucide. *Recommended:* keep the client's file and its
   `IconName` type, and redraw its paths from Lucide (ISC) — no new runtime
   dependency, no call site changes, and Lucide's notice added to the
   third-party licences the client ships.
4. **A home page.** `/` is the album grid today. The prototype opens on a home
   page: a featured playlist, "resume listening", recently added albums.
   *Recommended:* yes, with albums moving to `/albums`, built from what the
   API answers today:

   | Section | Source |
   |---------|--------|
   | Banner | One of the account's mixes (`/api/v2/mixes`), or failing that its most recently changed playlist (`updated_at`) |
   | Resume | The saved queue and its position (`/api/v2/queue`) |
   | Recently played | History, capped |
   | New albums | The album list, newest first |
   | Your playlists | The account's playlists |
   | Favourites | The existing favourites |

   The banner cannot be "the playlist last listened to": a play is recorded as
   a track, a time and whether it counted (`HistoryItem`), with nothing saying
   where it was started from. And history answers plays, not songs — each
   distinct track costs a request, which is why the history page resolves
   fifty at most. The home page shows far fewer.
5. **Explore and Manage.** Adopting the three-place architecture moves
   thirteen rail entries. *Recommended:* yes — it is what answers "everything
   is stuck together" — with every address unchanged.
6. **A Manage overview.** The prototype's dashboard shows counts, a week of
   listening and pending maintenance. *Recommended:* build it only from what
   the API already answers; anything that needs a new endpoint is left out of
   the first pass and listed.
7. **When it lands.** 2.6.0 is in beta and waits for its security audit.
   Merging a redesign into `main` now would put an untested interface into the
   stable. *Recommended:* cut `release/2.6` at `v2.6.0-beta.1`, as was done
   for 2.5.1, so that the stable is made from it with audit fixes only and
   `main` is free; the redesign ships as 2.7.0.

Not proposed, because the server has nothing behind them: switching profiles
from the account menu, and a first-run `/setup` page other than the existing
one.

Bookmarks are not in that list, though a first draft of this plan put them
there: `GET /api/v2/bookmarks` and `PUT`/`DELETE /api/v2/bookmarks/{track_id}`
exist, one bookmark per account and track, and the playing screen already sets
and removes them. They are carried through step 5. That a feature was nearly
planned away is the reason for step 0.

## 4. Constraints the work is held to

- **Behaviour does not change with the paint.** A step restyles or moves; it
  does not alter what a control does. The functional fixes of §7 are separate
  pull requests.
- **The e2e suite stays green at every step.** Its forty specs find things by
  role and name. A control keeps its accessible name unless the step says
  otherwise and updates the spec in the same pull request. Playwright runs in
  CI, not on the workstation.
- **Every new string exists in nine locales**, English first.
- **Accessibility is not traded.** Contrast tests stay, focus stays visible,
  the axe checks of the suite stay on, and reduced motion is honoured as the
  prototype already does.
- **The size limits hold**: 600 lines for a `.ts`/`.tsx` file, 800 for a
  stylesheet.
- **One stylesheet at the end.** New rules go into a new ordered set of parts;
  each step deletes the old rules it replaces, so the three old sheets shrink
  to nothing rather than gain a fourth layer for good.
- **No new framework.** Plain CSS and the existing dependencies, plus one font
  package.
- **Playback never stops for the interface.** Moving between the music and
  Manage, changing theme, opening and closing Now Playing, the browser's back
  and forward, a layout crossing a breakpoint: none of them interrupts the
  sound or loses the queue. The player stays mounted above whatever the page
  swaps.
- **Manage shows an account what it may do, and nothing else.** The prototype
  simulates roles; the client reads the real ones. A listener sees a music
  player with no server furniture. To be tried as an administrator with no
  library, a plain listener, a library's owner and a library's manager.
- **The rail stays light with many playlists.** It lists a handful (eight is
  the starting figure), then "All playlists"; the section folds, and scrolls
  on its own. A hundred and fifty playlists must not rebuild the crowding this
  plan starts from.
- **The wake stays.** The wave drawn along the progress bar (`--fe-wave`) is
  what the web player shares with the other WaveFlow applications; the new
  player bar keeps it.

## 5. The steps

One pull request each, in this order. Each leaves the client usable.

| # | Step | What it covers |
|---|------|----------------|
| 0 | Inventory | Every screen and what it can do, the endpoint behind each, the routes, who sees what; reference screenshots of the client as it is; timings on a fixed library to compare against later. A document, no code. |
| 1 | Foundations | The palette and its two themes, the fourteen presets over them, Manrope, the icons, radii and spacing as tokens; the primitives every screen uses — filled, quiet and icon buttons, fields, tabs, chips, the round play control. No layout moves. |
| 2 | The shell | The rail as a spaced list with the account's playlists in it; the top bar with history, search, theme and account; the player bar; on a phone, the bottom tabs and the mini player. |
| 3 | Home and Explore | The home page (decision 4) and the Explore hub (decision 5); the rail loses the entries the hub takes. |
| 4 | Lists and headers | The song row (heart and one menu), the album and artist grids, the banner header of an album, a playlist and an artist. |
| 5 | Listening | Now playing as a sheet over the page and as a full view, bookmarks, the queue, radio, podcasts. |
| 6 | Manage | The second rail, the maintenance sections and the administration under it, the overview (decision 6). |
| 7 | The rest | Settings, sign-in and its OIDC pages, `/authorize`, a share link, offline, not found. |
| 8 | Removal | Whatever is left of the three old stylesheets, Playfair, dead tokens; the README's screenshots retaken. |
| 9 | Validation | The campaign of §6 on the whole, before 2.7.0 is tagged. No pull request of its own unless it finds something. |

Steps 3 to 7 depend on 1 and 2 only, so they can be reordered.

The search field of step 2 is the existing search reached from everywhere,
not a second one: `Ctrl K` and `Cmd K`, the 250 ms delay the search page has
today, the address kept in step as `/search?q=…`, the selected library
respected, back restoring the page left and where it was scrolled to, and one
tap away on a phone.

## 6. What the whole is held to before it ships

| Subject | Requirement |
|---------|-------------|
| Behaviour | The existing Playwright suite, with no regression |
| Widths | 360, 390, 768, 1,024, 1,440 and 1,920 px |
| Themes | The fourteen presets, each through the contrast tests |
| Languages | The nine locales, the long strings in particular |
| Libraries | Empty, small, and twenty thousand tracks or more |
| Playlists | A hundred and fifty of them; duplicates; reordering |
| Accessibility | axe, the keyboard alone, visible focus, reduced motion |
| Playback | No interruption caused by navigating |
| Performance | The timings of step 0, taken again on the same data |
| Styles | One architecture; the three old generations gone |

### What the campaign measured, on 2026-12-31

On a real server, over a generated library of 22,083 tracks and 150 playlists,
a second one of 22 tracks with awkward names, an account that only listens and
an account with no library.

| Subject | Result |
|---------|--------|
| Widths | 47 pages at six widths, 282 views, and again with the player loaded: the layout defects found are fixed |
| Themes | 14 presets on 12 pages, axe on all 168: no WCAG A or AA violation |
| Languages | Eight translations, 47 pages, two widths, 752 views: nothing the English did not have |
| Keyboard | 14 pages by Tab alone: every stop named and ringed; rows of long lists stopped under the player, fixed |
| Playback | Chromium, Firefox and WebKit: no pause over eleven pages, the history and four widths; the queue outlives a reload |
| Playlists | 5,000 entries drawn and scrolled; a track held twice moved and removed on its own; more than about 400 tracks could not be written at once, fixed |

The timings of step 0 were never taken, so 2.6.0 was measured beside the new
client, on the same machine and the same library, medians in milliseconds:

| Page | 2.6.0 | New |
|------|-------|-----|
| Albums | 167 | 179 |
| Songs | 303 | 371 |
| Folders | 154 | 180 |
| A playlist of 5,000 | 873 | 890 |

Pages open in about the same time, and long lists scroll a little more
smoothly (the album grid's median frame is 20 ms against 27, on a machine that
draws without a graphics card). The files the browser loads weigh 1,110 kB
against 1,067.

Not covered: a real phone, Safari on macOS (WebKit on Linux stood in for it),
and a screen reader.

## 7. Defects fixed alongside, not inside

Reported in the same session, each its own small pull request:

- **A podcast's card opens it.** Today only the "Episodes" button does.
- **A station listed over `http`.** The directory gives `RTS Couleur 3` as
  `http://stream.srg-ssr.ch/…` while the same host answers over `https`. To
  decide: have the server offer the `https` form of an address when the
  directory gives `http` and the host answers, or leave the address and say
  what to do. Not verified beyond a single request to that host.
- **To check on a server running 2.6.0-beta.1**, since both already exist in
  the code (#579, #581): the progress of a podcast download, and reordering a
  playlist by dragging a row. If either is missing there, it is a defect.

Found by the [inventory](../analyses/web-client-inventory.md) of step 0, shown
working by the prototype and absent from the client — features to build, each
its own pull request, and the first three need the API read first:

- **Renaming a playlist.** The client has no call for it.
- **Adding a track to a playlist from its menu.** Today only a selection on
  Folders can.
- **A bookmark that seeks.** Pressing one plays the track from its start.
- **Reordering the queue.**

Search inside Songs needs nothing of its own: the top bar's field of step 2
is the answer.

## 8. What is not known

- Whether the API answers everything the Manage overview shows. Step 0 reads
  it endpoint by endpoint.
- How many of the presets need their accent adjusted over the new surfaces.
- The prototype was never run against a library of twenty thousand tracks;
  the virtualised lists of the client are kept, not replaced by its plain
  ones.
