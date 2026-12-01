/**
 * Whether this document has just signed out (RFC-031).
 *
 * The suppression belongs to the landing that follows a sign-out, not to the
 * tab: it lives in memory, so a new document — reloading, or coming back from
 * another site such as the dashboard — is a fresh visit and signs in again.
 * Keeping it in `sessionStorage` made the whole tab remember the sign-out, and
 * a later arrival was refused the automatic sign-in it should have had.
 */
let signedOut = false;

/** Called before the session is cleared, so the guard cannot outrun it. */
export function markSignedOut(): void {
  signedOut = true;
}

/** Whether the sign-in page was opened by this document's sign-out. */
export function signedOutJustNow(): boolean {
  return signedOut;
}

/** An explicit sign-in ends the suppression. */
export function clearSignedOut(): void {
  signedOut = false;
}
