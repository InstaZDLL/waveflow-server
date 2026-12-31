// Accounts and libraries as an administrator sees them; one's own keys.

import { queryOptions } from "@tanstack/react-query";
import {
  getLibrarySettings,
  listApiTokens,
  listLibraries,
  listLibraryMembers,
  listOwnApiTokens,
  listUsers,
  listWorkers,
  ownOidcLink,
  readOwnSubsonicCredential,
  signInMethods,
} from "../index";

export const apiTokensQuery = (username: string, open: boolean) =>
  queryOptions({
    queryKey: ["api-tokens", username],
    queryFn: () => listApiTokens(username),
    // Closed until asked for. This panel is rendered once per account, so
    // loading on mount meant one request per account every time the admin
    // screen opened — for a list almost nobody opens.
    enabled: open,
  });

/**
 * This account's own registered clients.
 *
 * Unconditional, unlike `apiTokensQuery`, which is gated on a disclosure
 * because the administration screen renders one per account. There is exactly
 * one of these and the page it sits on is about it.
 */
export const ownApiTokensQuery = () =>
  queryOptions({
    queryKey: ["own-api-tokens"],
    queryFn: listOwnApiTokens,
  });

/**
 * Whether this account holds a Subsonic credential.
 *
 * One of these, like the clients listing beside it, because the page it sits
 * on is about this account.
 */
export const ownSubsonicCredentialQuery = () =>
  queryOptions({
    queryKey: ["own-subsonic-credential"],
    queryFn: readOwnSubsonicCredential,
  });

/**
 * This account's link to the identity provider (RFC-031 decision 5); `null`
 * when the server has none.
 */
export const ownOidcLinkQuery = () =>
  queryOptions({
    queryKey: ["own-oidc-link"],
    queryFn: ownOidcLink,
  });

/** How this server signs people in: whether a provider is configured. */
export const signInMethodsQuery = () =>
  queryOptions({
    queryKey: ["sign-in-methods"],
    queryFn: signInMethods,
    staleTime: Number.POSITIVE_INFINITY,
  });

export const libraryMembersQuery = (libraryId: string, open: boolean) =>
  queryOptions({
    queryKey: ["library-members", libraryId],
    queryFn: () => listLibraryMembers(libraryId),
    enabled: open,
  });

/**
 * A library as an administrator manages it (RFC-021), asked for only once its
 * panel is open: the admin screen draws one per library.
 */
export const librarySettingsQuery = (libraryId: string, open: boolean) =>
  queryOptions({
    queryKey: ["library-settings", libraryId],
    queryFn: () => getLibrarySettings(libraryId),
    enabled: open,
  });

/**
 * The registry of external workers (RFC-033); administrators only.
 *
 * Asked again every half minute while it is on screen: a worker registered
 * here is started elsewhere, and its first `hello` is what the administrator
 * is waiting to see.
 */
export const WORKERS_REFRESH_MS = 30_000;

export const workersQuery = () =>
  queryOptions({
    queryKey: ["workers"],
    queryFn: listWorkers,
    refetchInterval: WORKERS_REFRESH_MS,
  });

/**
 * One library as the list answers it now: when it was last scanned, whichever
 * way the scan was started. Asked again on every arrival, and by the library
 * feed.
 */
export const libraryStateQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["library-state", libraryId],
    queryFn: async () => {
      const listed = await listLibraries();
      const found = listed.find((library) => library.id === libraryId);
      if (!found) throw new Error("The library is no longer listed");
      return found;
    },
    staleTime: 0,
  });

export const administrationQuery = () =>
  queryOptions({
    queryKey: ["administration"],
    queryFn: () => Promise.all([listLibraries(), listUsers()]),
  });
