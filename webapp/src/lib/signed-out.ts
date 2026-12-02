/**
 * Whether this document has just signed out (RFC-031).
 *
 * The suppression belongs to the landing that follows a sign-out, not to the
 * tab: it lives in memory, so a new document — reloading, or coming back from
 * another site such as the dashboard — is a fresh visit and signs in again.
 * Keeping it in `sessionStorage` made the whole tab remember the sign-out, and
 * a later arrival was refused the automatic sign-in it should have had.
 *
 * One landing can come in a new document: the return from the provider's own
 * sign-out (decision 13), which sends the browser back to `/login`, or a
 * reload while the sign-out is under way. For those the marker also crosses
 * in `sessionStorage`, written before the sign-out is sent, and the first
 * sign-in page that reads it takes it away, whichever document it is in, so
 * it covers that landing and no later visit, as the in-memory one does.
 */
let signedOut = false;

/** The one-use marker that crosses the provider's sign-out. */
const LEAVING_FOR_PROVIDER = "waveflow.signed-out-at-provider";

/** Called before the session is cleared, so the guard cannot outrun it. */
export function markSignedOut(): void {
  signedOut = true;
}

/**
 * Called before the sign-out is sent, so that the sign-in page the browser
 * lands on next — after the provider's sign-out, or after a reload in between —
 * does not start another sign-in on its own.
 */
export function markSignOutCrossing(): void {
  try {
    sessionStorage.setItem(LEAVING_FOR_PROVIDER, "1");
  } catch {
    // Without storage, the page the provider returns to may start a sign-in;
    // the provider's session is over, so it asks for credentials.
  }
}

/** Whether the sign-in page was opened by a sign-out, here or at the provider. */
export function signedOutJustNow(): boolean {
  try {
    if (sessionStorage.getItem(LEAVING_FOR_PROVIDER) !== null) {
      // Taken once, even by the page the in-memory flag already covers:
      // kept in memory from here on, so a second read in this document
      // agrees, and gone for any later one.
      sessionStorage.removeItem(LEAVING_FOR_PROVIDER);
      signedOut = true;
    }
  } catch {
    // No storage: nothing crossed, nothing to take.
  }
  return signedOut;
}

/** An explicit sign-in ends the suppression. */
export function clearSignedOut(): void {
  signedOut = false;
  try {
    sessionStorage.removeItem(LEAVING_FOR_PROVIDER);
  } catch {
    // Nothing kept.
  }
}
