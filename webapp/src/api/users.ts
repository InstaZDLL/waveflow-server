import type { ApiToken } from "./account";
import { call } from "./client";
import type { OidcLink } from "./oidc";

export type User = {
  id: string;
  username: string;
  role: "admin" | "user";
  disabled: boolean;
  has_subsonic_credential: boolean;
  folder_ids: string[];
  /** The identity at the provider this account is linked to (RFC-031). */
  oidc: OidcLink | null;
  /** The provider created it: its web password may be one nobody knows. */
  created_by_provider: boolean;
  /** The provider's admin group sets its role: a change by hand is refused. */
  role_managed_by_provider: boolean;
};

export const listApiTokens = (username: string) =>
  call<ApiToken[]>(
    `/api/v2/admin/users/${encodeURIComponent(username)}/tokens`,
  );

/** The secret comes back once and is never recoverable: only its hash is kept. */
export const createApiToken = (username: string, name: string) =>
  call<ApiToken & { secret: string }>(
    `/api/v2/admin/users/${encodeURIComponent(username)}/tokens`,
    { method: "POST", body: JSON.stringify({ name, scopes: [] }) },
  );

/** Revoke an API token belonging to an account. */
export const revokeApiToken = (username: string, tokenId: string) =>
  call<void>(
    `/api/v2/admin/users/${encodeURIComponent(username)}/tokens/${tokenId}`,
    { method: "DELETE" },
  );

export const listUsers = () => call<User[]>("/api/v2/admin/users");

/**
 * Creates an account with a web password, or, when the server signs in
 * through its provider alone (RFC-031 decision 7), without one: linked at once
 * to the `sub` given, or later by an invitation.
 */
export const createUser = (
  username: string,
  way: { web_password: string } | { oidc_subject?: string },
  role: "admin" | "user",
) =>
  call<User>("/api/v2/admin/users", {
    method: "POST",
    body: JSON.stringify({ username, ...way, role }),
  });

export const setUserDisabled = (username: string, disabled: boolean) =>
  call<User>(`/api/v2/admin/users/${encodeURIComponent(username)}`, {
    method: "PATCH",
    body: JSON.stringify({ disabled }),
  });

/**
 * Deletes an account and everything it owns. Refused with 409 for the owner of
 * a library, and as a 404 for the caller's own account.
 */
export const deleteUser = (username: string) =>
  call<void>(`/api/v2/admin/users/${encodeURIComponent(username)}`, {
    method: "DELETE",
  });

export const setSubsonicCredential = (username: string, password: string) =>
  call<{ api_key: string }>(
    `/api/v2/admin/users/${encodeURIComponent(username)}/subsonic-credential`,
    { method: "PUT", body: JSON.stringify({ password }) },
  );
