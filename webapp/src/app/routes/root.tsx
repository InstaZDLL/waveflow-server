// The root, the routes outside a session, the session gate and /authorize.
import { createRootRoute, createRoute, redirect } from "@tanstack/react-router";

import { ensureSession } from "../../api";
import { AuthorizePage } from "../../pages/root/authorize-page";
import { LoginPage } from "../../pages/root/login-page";
import { NotFoundPage } from "../../pages/root/not-found-page";
import { OfflinePage } from "../../pages/root/offline-page";
import { OidcInvitationPage } from "../../pages/root/oidc-invitation-page";
import { OidcReturnPage } from "../../pages/root/oidc-page";
import { SharePage } from "../../pages/root/share-page";
import { RootFrame, Shell } from "../shell";

export const rootRoute = createRootRoute({
  component: RootFrame,
  notFoundComponent: NotFoundPage,
});

export const loginRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/login",
  component: LoginPage,
});

/**
 * Where the identity provider sends the browser back (RFC-031 decision 3).
 * Beside the sign-in page: there is no session yet, and this page makes one.
 */
export const oidcReturnRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/login/oidc",
  component: OidcReturnPage,
});

/**
 * Where an administrator's invitation to link an account opens (RFC-031
 * decision 5). Beside the sign-in page: whoever opens it is not signed in,
 * and the provider signs them in.
 */
export const oidcInvitationRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/login/oidc/invitation",
  component: OidcInvitationPage,
});

/**
 * What a share link opens (RFC-020 decision 3). Beside the sign-in page and
 * not under `authed`: the person a link is sent to has no account, and a
 * session check would send them to a sign-in they cannot complete. The server
 * hands this shell out only at `/share/{token}`, to a browser asking for HTML.
 */
export const shareRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/share/$token",
  component: function ShareRoute() {
    const { token } = shareRoute.useParams();
    return <SharePage token={token} />;
  },
});

/**
 * The tracks kept for offline listening (RFC-022). Beside the sign-in page and
 * not under `authed`: it must open with no network, and a session check with
 * no server to answer it would send the listener to a sign-in that cannot
 * complete either.
 */
export const offlineRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/offline",
  component: OfflinePage,
});

/** Everything below requires a session; unauthenticated visitors land on /login. */
export const authedRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "authed",
  beforeLoad: async () => {
    if (!(await ensureSession())) {
      // Remember where the user was headed so a desktop authorisation link
      // survives the detour through sign-in instead of dropping its PKCE
      // parameters and forcing the client to start over.
      // Stored and re-read as a path only; safeInternalPath re-checks it on the
      // way out, since location.pathname can itself begin with "//".
      sessionStorage.setItem(
        "waveflow.after-login",
        window.location.pathname + window.location.search,
      );
      throw redirect({ to: "/login" });
    }
  },
  component: Shell,
});

export const authorizeRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/authorize",
  // Approving a desktop sign-in reads no library: an account that reaches
  // none must still be able to answer it.
  staticData: { libraryFree: true },
  component: AuthorizePage,
});
