// The first administrator's account (RFC-019), made before anyone can sign in.

import { serverUrl } from "./base";
import { ApiError, ORIGIN_REJECTED, SETUP_TOKEN_REJECTED } from "./client";

/** The `code` of a native JSON error, or nothing when the body is not one. */
async function errorCode(response: Response): Promise<unknown> {
  return response
    .json()
    .then((body: { code?: unknown }) => body?.code)
    .catch(() => undefined);
}

/**
 * Creates the first administrator. `setupToken` is the one-time token the
 * server wrote to `setup-token` in its data directory, or the value of
 * `WAVEFLOW_SETUP_TOKEN` when the operator chose one.
 */
export async function bootstrapAdmin(
  username: string,
  password: string,
  setupToken: string,
): Promise<void> {
  const response = await fetch(serverUrl("/api/v2/setup"), {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      username,
      password,
      setup_token: setupToken.trim(),
    }),
  });
  if (!response.ok) {
    // The token's refusal and the address's have their own codes, so the
    // screen can point at what to correct rather than at the password rules.
    const code = await errorCode(response);
    throw new ApiError(
      response.status,
      code === SETUP_TOKEN_REJECTED || code === ORIGIN_REJECTED
        ? code
        : "setup failed",
    );
  }
}
