import { call } from "./client";

export type AuthorizeRequest = {
  client_id: string;
  redirect_uri: string;
  code_challenge: string;
  code_challenge_method: string;
  state: string | null;
  device_name: string;
};

/**
 * Consents to a native sign-in, as the session this document holds and no
 * other.
 *
 * Without the renewal every other call gets on a `401`: renewing reads the
 * browser's cookie, which another tab may have handed to another account
 * since this page was drawn, and the retry would then link the device to an
 * account the page never named. The page renews by itself and looks at who
 * came back before it asks again.
 */
export const authorize = (request: AuthorizeRequest, renewed = false) =>
  call<{ redirect_to: string }>(
    "/api/v2/oauth/authorize",
    {
      method: "POST",
      body: JSON.stringify(request),
    },
    false,
    // The second asking, after the page renewed by itself: refused again,
    // the session is over, and the client ends it as it does for any call
    // whose renewal did not help.
    renewed,
  );

/**
 * The parameters an authorization response is made of. A redirect target that
 * already names one is refused, as the server refuses it: the response would
 * hold the parameter twice.
 */
const RESPONSE_PARAMETERS = [
  "code",
  "state",
  "error",
  "error_description",
  "iss",
];

/**
 * Mirrors the server's `validate_redirect_uri` policy.
 *
 * The consent screen navigates to the client's redirect target itself when the
 * user cancels, and that target arrives in the query string. Without this check
 * the page is an open redirect: no authorisation code leaks, but a crafted link
 * borrows the server's origin to bounce a visitor anywhere. The server remains
 * the authority for approvals; this guards the navigation the client performs.
 */
export function isAllowedRedirect(redirectUri: string): boolean {
  let url: URL;
  try {
    url = new URL(redirectUri);
  } catch {
    return false;
  }
  if (url.hash) return false;
  if (RESPONSE_PARAMETERS.some((name) => url.searchParams.has(name))) {
    return false;
  }
  switch (url.protocol) {
    case "http:":
      return ["127.0.0.1", "[::1]", "localhost"].includes(url.hostname);
    case "https:":
      return true;
    default:
      // A private-use scheme must be a reverse-domain name, never a bare word
      // another application could plausibly claim.
      return url.protocol.slice(0, -1).includes(".");
  }
}

/**
 * Where a refusal sends the browser: the client's redirect target with the
 * error, its `state` and `iss`, the origin that answered (RFC 9207).
 *
 * `issuer` is the origin the page is on. An approval names the same one: a
 * session opens only on the server's public URL or on the address its `Host`
 * confirms, and that is what the server puts in `iss`.
 */
export function deniedRedirect(
  redirectUri: string,
  state: string | null,
  issuer: string,
): string {
  const url = new URL(redirectUri);
  url.searchParams.set("error", "access_denied");
  if (state) url.searchParams.set("state", state);
  url.searchParams.set("iss", issuer);
  return url.toString();
}

/**
 * Narrows a remembered destination to a same-document path.
 *
 * The value is read back from storage and handed to `location.assign`, which
 * resolves far more than a path: `//host` is protocol-relative and leaves the
 * origin entirely, and a `javascript:` value would execute. Only a single
 * leading slash followed by a non-slash, non-backslash character is a path —
 * browsers normalise backslashes, so `/\host` escapes just like `//host`.
 *
 * A control character (U+0000–U+001F, U+007F) refuses the value wherever it
 * stands: the URL parser strips tabs and line breaks before it resolves, so
 * `/\t/host` becomes `//host` and the second-character check never sees it.
 */
export function safeInternalPath(value: string | null): string | null {
  if (!value || value.length < 1) return null;
  if (value[0] !== "/") return null;
  if (value[1] === "/" || value[1] === "\\") return null;
  if (hasControlCharacter(value)) return null;
  return value;
}

function hasControlCharacter(value: string): boolean {
  for (let i = 0; i < value.length; i++) {
    const code = value.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}
