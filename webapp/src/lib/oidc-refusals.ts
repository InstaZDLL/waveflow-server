/**
 * The refusals the server names (RFC-031 decision 11), and the message that
 * says what each one means. Shared by the page the provider returns to and
 * the sign-in page it sends the person back to, so a refusal is worded the
 * same way wherever it is shown.
 */
export const OIDC_REFUSAL_MESSAGES = {
  oidc_failed: "oidc.failed",
  oidc_cancelled: "oidc.cancelled",
  oidc_unavailable: "oidc.unavailable",
  oidc_not_allowed: "oidc.notAllowed",
  oidc_account_unavailable: "oidc.accountUnavailable",
  oidc_link_conflict: "identity.linkConflict",
  oidc_setup_closed: "oidc.setupClosed",
} as const;

export type OidcRefusal = keyof typeof OIDC_REFUSAL_MESSAGES;

/** Whether a value from the URL or an `ApiError` names a known refusal. */
export function isOidcRefusal(value: string | null): value is OidcRefusal {
  // Its own keys only: `in` would also admit `constructor` and the other
  // names every object inherits, all of which a URL can carry.
  return value !== null && Object.hasOwn(OIDC_REFUSAL_MESSAGES, value);
}
