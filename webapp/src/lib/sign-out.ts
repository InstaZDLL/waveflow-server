import { logout } from "../api";
import {
  clearSignedOut,
  markSignedOut,
  markSignOutCrossing,
} from "./signed-out";

/** Where the sign-in page sends the browser once somebody has signed in. */
const AFTER_LOGIN = "waveflow.after-login";

/** The sign-out that is out, if one is. */
let asking: Promise<string | null> | null = null;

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
 * A sign-out the server did not confirm is not one, and is never passed off
 * as one: `logout` then keeps the session this document holds, the marks of
 * a sign-out and the address to come back to are taken away again, and
 * `onRefused` is called in place of the way to the sign-in page. The caller
 * says so where the person asked. Going to the sign-in page all the same, as
 * this once did so that a server that is down held nobody on a page, left
 * the browser's cookie good behind a screen that said otherwise: the next
 * page opened signed the same account back in, with no credentials asked,
 * for whoever had been handed the browser.
 */
export async function signOut(
  toSignIn: () => Promise<void> | void,
  returnTo?: string,
  onRefused?: (failure: unknown) => void,
  /** The account the caller shows, when it is not simply the one held. */
  account?: string,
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
    // One asking of the server, shared by whoever asks while it is out: a
    // second one would be refused, its cookies gone with the first one's
    // answer, and each caller would then tell a different story. What each
    // does with the answer, its own return address and its own refusal, is
    // its own.
    asking ??= logout(account).finally(() => {
      asking = null;
    });
    away = await asking;
  } catch (failure) {
    // Not signed out, then, and nothing left saying otherwise: neither the
    // marks that keep the sign-in page from signing in by itself, nor the
    // address to come back to.
    clearSignedOut();
    if (returnTo !== undefined) {
      try {
        sessionStorage.removeItem(AFTER_LOGIN);
      } catch {
        // Nothing was kept.
      }
    }
    onRefused?.(failure);
    return;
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
