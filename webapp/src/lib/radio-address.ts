// What a station address must be, checked where it is typed and listed.

/**
 * The same rule the server applies, applied early enough to say so.
 *
 * Absolute, `http` or `https`. The point is not to protect the server — it
 * validates for itself, and it has to, since the facade accepts the same
 * writes — but to tell somebody typing why the button is refusing them instead
 * of making them send a request to find out.
 */
export function isPlayableAddress(value: string): boolean {
  const trimmed = value.trim();
  if (!trimmed) return false;
  try {
    const url = new URL(trimmed);
    return url.protocol === "http:" || url.protocol === "https:";
  } catch {
    return false;
  }
}

/**
 * Whether the browser will refuse this station outright.
 *
 * A clear-text stream on a page served over TLS is mixed content, and every
 * current browser blocks it in the audio element without asking. The server
 * stores such an address quite happily — it never fetches it, so nothing there
 * can tell — and the failure then arrives as a stream that simply does not
 * play. Saying it in advance is the only place this can be said usefully.
 */
export function isBlockedAsMixedContent(
  streamUrl: string,
  pageProtocol: string,
): boolean {
  if (pageProtocol !== "https:") return false;
  // The scheme is matched as the browser reads it, in any case: `HTTP://` is
  // blocked as surely as `http://`.
  try {
    return new URL(streamUrl.trim()).protocol === "http:";
  } catch {
    return false;
  }
}
