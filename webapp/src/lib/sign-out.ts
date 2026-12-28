import { logout } from "../api";
import {
  clearSignedOut,
  markSignedOut,
  markSignOutCrossing,
} from "./signed-out";

/** Where the sign-in page sends the browser once somebody has signed in. */
const AFTER_LOGIN = "waveflow.after-login";

/**
 * Signs out, from wherever the client offers it: the sidebar, the phone's
 * More sheet, the consent page of a native sign-in.
 *
 * One function so that the three cannot drift: each must mark the landing
 * as a sign-out before the session goes, and each must follow the identity
 * provider's own sign-out when the server names one.
 *
 * `returnTo` is a path of this client to come back to once somebody has
 * signed in again, which is how the consent page changes account without
 * losing the request it was opened with. The sign-in page reads it as it
 * reads the one the session gate leaves, and checks it the same way.
 *
 * `onRefused` is for a caller that must not call a sign-out done when the
 * server did not answer it. The browser's cookie may then still be good, and
 * the next page opened would sign the same account back in with no
 * credentials asked: where the point of signing out is to hand the browser
 * to somebody else, that is the one outcome not to pass over. With it, the
 * marks of a sign-out and the address to come back to are taken away again
 * and the caller is told. What this document held of the session is gone
 * all the same, `logout` drops it whatever the server said, and whether the
 * server ended the session is not known: the caller reads its page again
 * from the server rather than go on from here. Without `onRefused` the
 * browser goes to the sign-in page whatever the server said, so that a
 * server that is down does not hold anyone on a page.
 */
export async function signOut(
  toSignIn: () => Promise<void> | void,
  returnTo?: string,
  onRefused?: () => void,
): Promise<void> {
  // Set before signing out: clearing the session can make the route guard
  // redirect to /login, and the flag has to survive that. It is in memory, so
  // it covers this landing and no later visit: coming back from the dashboard
  // is a fresh sign-in.
  markSignedOut();
  // And for the next document, should the sign-in page come in one: the
  // provider's return, or a reload in between.
  markSignOutCrossing();
  if (returnTo !== undefined) {
    try {
      // The tab's own storage, so it is still there when the provider's
      // sign-out brings the browser back in a new document.
      sessionStorage.setItem(AFTER_LOGIN, returnTo);
    } catch {
      // Without storage the next sign-in lands on the home page, and the
      // native client's request has to be started again.
    }
  }
  let away: string | null = null;
  try {
    away = await logout();
  } catch {
    // logout always clears local session state in its finally block; an
    // unavailable server must not trap the user here.
    if (onRefused) {
      // Not signed out, then, and nothing left saying otherwise: neither the
      // marks that keep the sign-in page from signing in by itself, nor the
      // address to come back to.
      clearSignedOut();
      try {
        sessionStorage.removeItem(AFTER_LOGIN);
      } catch {
        // Nothing was kept.
      }
      onRefused();
      return;
    }
  }
  // A session the provider opened, with signing out of it on (RFC-031
  // decision 13): the provider ends its own session and sends the browser
  // back to the sign-in page.
  if (away) {
    window.location.assign(away);
    return;
  }
  await toSignIn();
}
