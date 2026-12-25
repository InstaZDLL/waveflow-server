import { serverUrl } from "./base";
import {
  ApiError,
  artworkUrls,
  renewFor,
  session,
  sessionGeneration,
  settledArtworkUrls,
} from "./client";
import {
  playlistCoverArtworkPrefix,
  playlistOfCoverArtworkId,
} from "./playlists";
import { podcastShowOfArtworkId } from "./podcast-directory";

/**
 * How long a directory show's picture is held: the private lifetime the
 * server gives the route. A content hash names its bytes for ever; a show
 * names whichever picture it has now, and a tab left open for days would
 * otherwise keep the one it had.
 */
const SHOW_PICTURE_LIFETIME_MS = 24 * 60 * 60 * 1000;

/** When each directory show's picture was asked for, by its artwork id. */
const showPicturesAsked = new Map<string, number>();

/** Drops a directory show's picture once its lifetime is over. */
function expire(id: string): void {
  const asked = showPicturesAsked.get(id);
  if (asked === undefined || Date.now() - asked < SHOW_PICTURE_LIFETIME_MS) {
    return;
  }
  showPicturesAsked.delete(id);
  // Its bytes are let go with it, or a tab left open would hold a picture
  // more for each show and each day. A row still on screen goes on drawing
  // the image it has loaded: revoking an address takes nothing from what
  // was already read through it.
  const held = settledArtworkUrls.get(id);
  if (held) URL.revokeObjectURL(held);
  artworkUrls.delete(id);
  settledArtworkUrls.delete(id);
}

/**
 * Lets go of a playlist's older covers, as one of a new version is asked for.
 *
 * A content hash names one image for ever, and its bytes are worth holding
 * for the session. A playlist's cover is named by its version, and every
 * edit that changes its first albums makes another: held like the rest, a
 * tab left open through an evening of reordering would keep one image a
 * move.
 *
 * The version asked for just before is kept beside the new one. A listing
 * held from before an edit still names it, and the grid draws from that
 * listing while it is read again: let go at once, the tile would ask for the
 * old cover, lose the new one to it, and ask for the new one a second time.
 * Anything older than those two goes, bytes and all. A tile still drawing an
 * image that went goes on drawing it: revoking an address takes nothing from
 * what was already read through it.
 */
function forgetOlderCovers(playlist: string, id: string): void {
  const prefix = playlistCoverArtworkPrefix(playlist);
  // In the order they were asked for, which is the order a `Map` keeps.
  const others = [...artworkUrls.keys()].filter(
    (other) => other !== id && other.startsWith(prefix),
  );
  for (const other of others.slice(0, -1)) {
    const held = settledArtworkUrls.get(other);
    if (held) URL.revokeObjectURL(held);
    else
      void artworkUrls
        .get(other)
        ?.then((url) => url && URL.revokeObjectURL(url));
    artworkUrls.delete(other);
    settledArtworkUrls.delete(other);
  }
}

/** What is already held for this artwork, or `null` if nothing is yet. */
export function cachedArtworkUrl(id: string | null): string | null {
  if (!id) return null;
  expire(id);
  return settledArtworkUrls.get(id) ?? null;
}

async function loadArtworkUrl(
  id: string,
  retry = true,
): Promise<string | null> {
  const headers = new Headers();
  if (session) headers.set("authorization", `Bearer ${session.access_token}`);
  // Whose session this attempt speaks for; see `renewFor`.
  const generation = sessionGeneration;
  // A directory show's picture is not in the artwork store: it has a route
  // of its own, named by the show.
  const show = podcastShowOfArtworkId(id);
  // Nor is a playlist's cover: the server composes it for whoever asks, and
  // serves it from the playlist. Its id here carries the version it was
  // listed with, so an absence is as lasting as a content hash's.
  const playlist = playlistOfCoverArtworkId(id);
  const path =
    show !== null
      ? `/api/v2/podcasts/directory/shows/${encodeURIComponent(show)}/artwork`
      : playlist !== null
        ? `/api/v2/playlists/${encodeURIComponent(playlist)}/cover`
        : `/api/v2/artwork/${encodeURIComponent(id)}`;
  const response = await fetch(serverUrl(path), { headers });
  if (response.status === 401 && retry && (await renewFor(generation))) {
    return loadArtworkUrl(id, false);
  }
  // The same distinction `canvasUrl` makes above, and for the same reason: a
  // 404 is the server saying it holds no such artwork, which is an answer; any
  // other failure is a server that could not answer, which is not one. They
  // collapsed into the same `null` here and were then held for the session, so
  // a single blip left a cover grey until the tab was reloaded.
  //
  // An id here is a content hash — every caller passes `artwork_hash` — so a
  // 404 is about immutable content and is worth keeping. Re-asking it on every
  // mount would put back the request storm lazy loading exists to prevent.
  //
  // A show's picture is neither: the server holds its absence for a minute
  // and then tries again, so its 404 is not remembered here either.
  if (response.status === 404 && show === null) return null;
  if (!response.ok) {
    throw new ApiError(response.status, `GET ${path}`);
  }
  return URL.createObjectURL(await response.blob());
}

/** Resolve authenticated artwork to a browser-safe object URL for <img>. */
export function artworkUrl(id: string | null): Promise<string | null> {
  if (!id) return Promise.resolve(null);
  expire(id);
  const cached = artworkUrls.get(id);
  if (cached) return cached;
  if (podcastShowOfArtworkId(id) !== null)
    showPicturesAsked.set(id, Date.now());
  const playlist = playlistOfCoverArtworkId(id);
  if (playlist !== null) forgetOlderCovers(playlist, id);
  const pending: Promise<string | null> = loadArtworkUrl(id).then(
    (url) => {
      // Only while this is still the request being waited on. A session change
      // empties both maps and revokes the object URLs, and a load started for
      // the account that left would otherwise land here afterwards — putting a
      // revoked URL back under a key the next account reads.
      if (artworkUrls.get(id) === pending) settledArtworkUrls.set(id, url);
      return url;
    },
    () => {
      // Not an answer, so nothing is remembered: the entry is dropped and the
      // next mount asks again. `null` is returned rather than rethrown because
      // a cover that could not be fetched is a placeholder, not a broken page.
      if (artworkUrls.get(id) === pending) artworkUrls.delete(id);
      return null;
    },
  );
  artworkUrls.set(id, pending);
  return pending;
}
