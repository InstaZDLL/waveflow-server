// The glyphs are Lucide's (https://lucide.dev), redrawn here as paths so the
// client ships no icon package. Their licence is `public/licenses/lucide.txt`:
// kept under `public/` so that the build copies it, and it travels with the
// binary that embeds the client. A name says what the glyph is *for* in this
// client, and maps to the Lucide glyph named in the comment above it.
import type { ReactNode } from "react";

export type IconName =
  | "albums"
  | "artists"
  | "songs"
  | "search"
  | "genres"
  | "random"
  | "history"
  | "lyrics"
  | "heart"
  | "playlists"
  | "queue"
  | "addToPlaylist"
  | "grip"
  | "shares"
  | "admin"
  | "logout"
  | "repeat"
  | "repeatOne"
  | "volume"
  | "muted"
  | "previous"
  | "play"
  | "pause"
  | "stop"
  | "next"
  | "edit"
  | "scrobbling"
  | "more"
  | "close"
  | "check"
  | "upload"
  | "radio"
  | "clip"
  | "info"
  | "download"
  | "folder"
  | "back"
  | "inbox"
  | "quality"
  | "stats"
  | "podcasts"
  | "maintenance"
  | "chevronLeft"
  | "chevronRight"
  | "chevronDown"
  | "chevronUp"
  | "expand"
  | "bookmark"
  | "sun"
  | "moon"
  | "home"
  | "explore"
  | "attention"
  | "missing"
  | "duplicates"
  | "database"
  | "accounts"
  | "activity"
  | "update"
  | "worker"
  | "scan";

const paths: Record<IconName, ReactNode> = {
  // Lucide `disc-3`. A record.
  albums: (
    <>
      <circle cx="12" cy="12" r="10" />
      <path d="M6 12c0-1.7.7-3.2 1.8-4.2" />
      <circle cx="12" cy="12" r="2" />
      <path d="M18 12c0 1.7-.7 3.2-1.8 4.2" />
    </>
  ),
  // Lucide `mic-vocal`. A microphone held up: who performs.
  artists: (
    <>
      <path d="m11 7.601l-5.994 8.19a1 1 0 0 0 .1 1.298l.817.818a1 1 0 0 0 1.314.087L15.09 12" />
      <path d="M16.5 21.174C15.5 20.5 14.372 20 13 20c-2.058 0-3.928 2.356-6 2s-2.775-3.369-1.5-4.5" />
      <circle cx="16" cy="7" r="5" />
    </>
  ),
  // Lucide `music`. A note.
  songs: (
    <>
      <path d="M9 18V5l12-2v13" />
      <circle cx="6" cy="18" r="3" />
      <circle cx="18" cy="16" r="3" />
    </>
  ),
  // Lucide `search`.
  search: (
    <>
      <path d="m21 21l-4.34-4.34" />
      <circle cx="11" cy="11" r="8" />
    </>
  ),
  // Lucide `tags`. Labels, which is what a genre is on a file.
  genres: (
    <>
      <path d="M13.172 2a2 2 0 0 1 1.414.586l6.71 6.71a2.4 2.4 0 0 1 0 3.408l-4.592 4.592a2.4 2.4 0 0 1-3.408 0l-6.71-6.71A2 2 0 0 1 6 9.172V3a1 1 0 0 1 1-1zM2 7v6.172a2 2 0 0 0 .586 1.414l6.71 6.71a2.4 2.4 0 0 0 3.191.193" />
      <circle cx="10.5" cy="6.5" r=".5" fill="currentColor" />
    </>
  ),
  // Lucide `shuffle`.
  random: (
    <>
      <path d="m18 14l4 4l-4 4m0-20l4 4l-4 4" />
      <path d="M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22M2 6h1.972a4 4 0 0 1 3.6 2.2M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45" />
    </>
  ),
  // Lucide `history`.
  history: (
    <>
      <path d="M3 12a9 9 0 1 0 9-9a9.75 9.75 0 0 0-6.74 2.74L3 8" />
      <path d="M3 3v5h5m4-1v5l4 2" />
    </>
  ),
  // Lucide `headphones`. The screen of what is playing, lyrics included.
  lyrics: (
    <path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3" />
  ),
  // Lucide `heart`.
  heart: (
    <path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676a.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5" />
  ),
  // Lucide `library`. Spines on a shelf: sets kept together.
  playlists: <path d="m16 6l4 14M12 6v14M8 8v12M4 4v16" />,
  // Lucide `list-music`. A list with a note: what plays next.
  queue: (
    <>
      <path d="M16 5H3m8 7H3m8 7H3m18-3V5" />
      <circle cx="18" cy="16" r="3" />
    </>
  ),
  // Lucide `list-plus`. A list, and one more thing in it.
  addToPlaylist: <path d="M16 5H3m8 7H3m13 7H3m15-10v6m3-3h-6" />,
  // Lucide `grip-vertical`. Dots to hold a row by.
  grip: (
    <>
      <circle cx="9" cy="5" r="1" />
      <circle cx="9" cy="12" r="1" />
      <circle cx="9" cy="19" r="1" />
      <circle cx="15" cy="5" r="1" />
      <circle cx="15" cy="12" r="1" />
      <circle cx="15" cy="19" r="1" />
    </>
  ),
  // Lucide `share-2`.
  shares: (
    <>
      <circle cx="18" cy="5" r="3" />
      <circle cx="6" cy="12" r="3" />
      <circle cx="18" cy="19" r="3" />
      <path d="m8.59 13.51l6.83 3.98m-.01-10.98l-6.82 3.98" />
    </>
  ),
  // Lucide `settings`. A cog: the account's settings, administration among them.
  admin: (
    <>
      <path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0a2.34 2.34 0 0 0 3.319 1.915a2.34 2.34 0 0 1 2.33 4.033a2.34 2.34 0 0 0 0 3.831a2.34 2.34 0 0 1-2.33 4.033a2.34 2.34 0 0 0-3.319 1.915a2.34 2.34 0 0 1-4.659 0a2.34 2.34 0 0 0-3.32-1.915a2.34 2.34 0 0 1-2.33-4.033a2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  // Lucide `log-out`.
  logout: (
    <path d="m16 17l5-5l-5-5m5 5H9m0 9H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
  ),
  // Lucide `repeat`.
  repeat: (
    <>
      <path d="m17 2l4 4l-4 4" />
      <path d="M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4l4-4" />
      <path d="M21 13v1a4 4 0 0 1-4 4H3" />
    </>
  ),
  // Lucide `repeat-1`.
  repeatOne: (
    <>
      <path d="m17 2l4 4l-4 4" />
      <path d="M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4l4-4" />
      <path d="M21 13v1a4 4 0 0 1-4 4H3m8-8h1v4" />
    </>
  ),
  // Lucide `volume-2`.
  volume: (
    <path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298zM16 9a5 5 0 0 1 0 6m3.364 3.364a9 9 0 0 0 0-12.728" />
  ),
  // Lucide `volume-x`.
  muted: (
    <path d="M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298zm5.5 9.798l5-5m-5 0l5 5" />
  ),
  // Lucide `skip-back`.
  previous: (
    <path d="M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432zM3 20V4" />
  ),
  // Lucide `play`.
  play: (
    <path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" />
  ),
  // Lucide `pause`.
  pause: (
    <>
      <rect width="5" height="18" x="14" y="3" rx="1" />
      <rect width="5" height="18" x="5" y="3" rx="1" />
    </>
  ),
  // Lucide `square`. A square: what a live station does instead of pausing.
  stop: <rect width="18" height="18" x="3" y="3" rx="2" />,
  // Lucide `skip-forward`.
  next: (
    <path d="M21 4v16M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z" />
  ),
  // Lucide `pencil`.
  edit: (
    <path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4" />
  ),
  // Lucide `activity`. A pulse: listens leaving for another service.
  scrobbling: (
    <path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" />
  ),
  // Lucide `ellipsis`.
  more: (
    <>
      <circle cx="12" cy="12" r="1" />
      <circle cx="19" cy="12" r="1" />
      <circle cx="5" cy="12" r="1" />
    </>
  ),
  // Lucide `check`. Done: an episode heard to the end.
  check: <path d="M20 6 9 17l-5-5" />,
  // Lucide `x`.
  close: <path d="M18 6L6 18M6 6l12 12" />,
  // Lucide `upload`.
  upload: (
    <path d="M12 3v12m5-7l-5-5l-5 5m14 7v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
  ),
  // Lucide `radio`.
  radio: (
    <>
      <path d="M16.247 7.761a6 6 0 0 1 0 8.478m2.828-11.306a10 10 0 0 1 0 14.134m-14.15 0a10 10 0 0 1 0-14.134m2.828 11.306a6 6 0 0 1 0-8.478" />
      <circle cx="12" cy="12" r="2" />
    </>
  ),
  // Lucide `clapperboard`. A music video.
  clip: (
    <path d="m12.296 3.464l3.02 3.956M20.2 6L3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3zM3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zm3.18-5.724l3.1 3.899" />
  ),
  // Lucide `info`.
  info: (
    <>
      <circle cx="12" cy="12" r="10" />
      <path d="M12 16v-4m0-4h.01" />
    </>
  ),
  // Lucide `download`.
  download: (
    <>
      <path d="M12 15V3m9 12v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
      <path d="m7 10l5 5l5-5" />
    </>
  ),
  // Lucide `folder`.
  folder: (
    <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
  ),
  // Lucide `arrow-left`.
  back: <path d="m12 19l-7-7l7-7m7 7H5" />,
  // Lucide `chevron-left` and `chevron-right`: the history, back and forward.
  chevronLeft: <path d="m15 18l-6-6l6-6" />,
  chevronRight: <path d="m9 18l6-6l-6-6" />,
  // Lucide `chevron-down`. Something opens below.
  chevronDown: <path d="m6 9l6 6l6-6" />,
  // Lucide `chevron-up`. The player opened out.
  chevronUp: <path d="m18 15l-6-6l-6 6" />,
  // Lucide `maximize-2`. What is playing, on a page of its own.
  expand: <path d="M15 3h6v6m0-6l-7 7M3 21l7-7m-1 7H3v-6" />,
  // Lucide `bookmark`. A saved position.
  bookmark: <path d="m19 21l-7-4l-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z" />,
  // Lucide `sun`. The light theme.
  sun: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32l1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
    </>
  ),
  // Lucide `house`.
  home: (
    <>
      <path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" />
      <path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </>
  ),
  // Lucide `grid-2x2`. Tiles: the hub that leads to the rest.
  explore: (
    <>
      <path d="M12 3v18M3 12h18" />
      <rect x="3" y="3" width="18" height="18" rx="2" />
    </>
  ),
  // Lucide `moon`. The dark theme.
  moon: <path d="M12 3a6 6 0 0 0 9 9a9 9 0 1 1-9-9" />,
  // Lucide `inbox`. Where received files wait to be sorted.
  inbox: (
    <>
      <path d="M22 12h-6l-2 3h-4l-2-3H2" />
      <path d="M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11" />
    </>
  ),
  // Lucide `audio-lines`. A spectrum: what the audio itself says.
  quality: <path d="M2 10v3m4-7v11m4-14v18m4-13v7m4-10v13m4-8v3" />,
  // Lucide `chart-column`. Bars: a count of listens.
  stats: <path d="M3 3v16a2 2 0 0 0 2 2h16m-3-4V9m-5 8V5M8 17v-3" />,
  // Lucide `podcast`.
  podcasts: (
    <>
      <path
        fill="currentColor"
        d="M13 17a1 1 0 1 0-2 0l.5 4.5a.5.5 0 0 0 1 0z"
      />
      <path d="M16.85 18.58a9 9 0 1 0-9.7 0" />
      <path d="M8 14a5 5 0 1 1 8 0" />
      <circle cx="12" cy="11" r="1" fill="currentColor" />
    </>
  ),
  // Lucide `wrench`. A spanner: the pages that put the library right.
  maintenance: (
    <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z" />
  ),
  // Lucide `triangle-alert`. What waits for somebody to look at it.
  attention: (
    <>
      <path d="m21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" />
      <path d="M12 9v4m0 4h.01" />
    </>
  ),
  // Lucide `file-x`. A file the scans can no longer find.
  missing: (
    <>
      <path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z" />
      <path d="M14 2v5a1 1 0 0 0 1 1h5m-5.5 4.5l-5 5m0-5l5 5" />
    </>
  ),
  // Lucide `copy`. One recording held twice.
  duplicates: (
    <>
      <rect width="14" height="14" x="8" y="8" rx="2" ry="2" />
      <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
    </>
  ),
  // Lucide `database`. The libraries, as the server holds them.
  database: (
    <>
      <ellipse cx="12" cy="5" rx="9" ry="3" />
      <path d="M3 5v14a9 3 0 0 0 18 0V5" />
      <path d="M3 12a9 3 0 0 0 18 0" />
    </>
  ),
  // Lucide `users`.
  accounts: (
    <>
      <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M16 3.128a4 4 0 0 1 0 7.744M22 21v-2a4 4 0 0 0-3-3.87" />
      <circle cx="9" cy="7" r="4" />
    </>
  ),
  // Lucide `activity`. What the server is doing now.
  activity: (
    <path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" />
  ),
  // Lucide `circle-arrow-up`. A newer version of the server.
  update: (
    <>
      <circle cx="12" cy="12" r="10" />
      <path d="m16 12l-4-4l-4 4m4 4V8" />
    </>
  ),
  // Lucide `bot`. A program that works beside the server.
  worker: (
    <>
      <path d="M12 8V4H8" />
      <rect width="16" height="12" x="4" y="8" rx="2" />
      <path d="M2 14h2m16 0h2m-7-1v2m-6-2v2" />
    </>
  ),
  // Lucide `refresh-cw`. Read the folder again.
  scan: (
    <>
      <path d="M3 12a9 9 0 0 1 9-9a9.75 9.75 0 0 1 6.74 2.74L21 8" />
      <path d="M21 3v5h-5m5 4a9 9 0 0 1-9 9a9.75 9.75 0 0 1-6.74-2.74L3 16" />
      <path d="M8 16H3v5" />
    </>
  ),
};

export function Icon({
  name,
  size = 20,
  filled = false,
}: {
  name: IconName;
  size?: number;
  /** Fills the glyph instead of outlining it, for on/off pairs like a heart. */
  filled?: boolean;
}) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {paths[name]}
    </svg>
  );
}
